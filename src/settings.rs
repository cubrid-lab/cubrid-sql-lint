//! Rule settings and the project configuration file.
//!
//! Precedence, lowest to highest: rule defaults, the configuration file,
//! explicit command-line settings. Each layer replaces the level of the rules
//! it names and leaves the others alone.
//!
//! ```toml
//! # cubrid-sql-lint.toml
//! fail-on = "error"      # "error" or "warning"
//!
//! [rules]
//! CSL1001 = "error"      # "error", "warning" or "off"
//! CSL2001 = "off"
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::Spanned;

use crate::diagnostic::Severity;
use crate::position::{LineIndex, Position};
use crate::rules::{self, RULES, RuleInfo};

/// The name the command line looks for in the working directory.
pub const CONFIG_FILE_NAME: &str = "cubrid-sql-lint.toml";

/// How a rule runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleLevel {
    Off,
    Warning,
    Error,
}

impl RuleLevel {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(RuleLevel::Off),
            "warning" => Some(RuleLevel::Warning),
            "error" => Some(RuleLevel::Error),
            _ => None,
        }
    }

    pub fn severity(self) -> Option<Severity> {
        match self {
            RuleLevel::Off => None,
            RuleLevel::Warning => Some(Severity::Warning),
            RuleLevel::Error => Some(Severity::Error),
        }
    }
}

impl From<Severity> for RuleLevel {
    fn from(s: Severity) -> Self {
        match s {
            Severity::Warning => RuleLevel::Warning,
            Severity::Error => RuleLevel::Error,
        }
    }
}

/// Effective settings for one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    levels: BTreeMap<&'static str, RuleLevel>,
    /// Rule findings at or above this severity fail a check.
    pub fail_on: Severity,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            levels: RULES
                .iter()
                .map(|r| (r.id, r.default_severity.into()))
                .collect(),
            fail_on: Severity::Error,
        }
    }
}

/// A configuration or override that cannot be used, with its location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    /// The configuration file, or `None` for a command-line setting.
    pub path: Option<PathBuf>,
    pub position: Option<Position>,
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.path, self.position) {
            (Some(p), Some(pos)) => write!(f, "{}:{}:{}: ", p.display(), pos.line, pos.column)?,
            (Some(p), None) => write!(f, "{}: ", p.display())?,
            (None, _) => {}
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawConfig {
    fail_on: Option<Spanned<String>>,
    rules: Option<BTreeMap<Spanned<String>, Spanned<String>>>,
}

fn known_rules() -> String {
    RULES.iter().map(|r| r.id).collect::<Vec<_>>().join(", ")
}

fn lookup_rule(id: &str) -> Result<&'static RuleInfo, String> {
    rules::rule(id).ok_or_else(|| format!("unknown rule `{id}`; known rules: {}", known_rules()))
}

fn parse_level(text: &str, rule: &str) -> Result<RuleLevel, String> {
    RuleLevel::parse(text).ok_or_else(|| {
        format!("invalid level `{text}` for rule {rule}; use \"error\", \"warning\" or \"off\"")
    })
}

fn parse_fail_on(text: &str) -> Result<Severity, String> {
    match text {
        "error" => Ok(Severity::Error),
        "warning" => Ok(Severity::Warning),
        _ => Err(format!(
            "invalid fail-on `{text}`; use \"error\" or \"warning\""
        )),
    }
}

impl Settings {
    /// The level of rule `id`, or `None` for an unknown rule.
    pub fn level(&self, id: &str) -> Option<RuleLevel> {
        rules::rule(id).and_then(|r| self.levels.get(r.id).copied())
    }

    /// The severity a finding of rule `id` gets, or `None` if it is off.
    pub fn severity(&self, id: &str) -> Option<Severity> {
        self.level(id).and_then(RuleLevel::severity)
    }

    pub fn set_level(&mut self, rule: &RuleInfo, level: RuleLevel) {
        self.levels.insert(rule.id, level);
    }

    /// Applies a configuration file's text on top of these settings. On an
    /// error the settings stay as they were.
    pub fn apply_toml(&mut self, text: &str, path: Option<&Path>) -> Result<(), ConfigError> {
        let index = LineIndex::new(text);
        let err = |span: Option<std::ops::Range<usize>>, message: String| ConfigError {
            path: path.map(Path::to_path_buf),
            position: span.map(|s| index.position(s.start)),
            message,
        };
        let raw: RawConfig = toml::from_str(text).map_err(|e| {
            let mut message = e.message().trim_end().to_string();
            if message.starts_with("unknown field") {
                message.push_str("; valid keys are `fail-on` and `[rules]`");
            }
            err(e.span(), message)
        })?;
        let mut next = self.clone();
        if let Some(f) = raw.fail_on {
            next.fail_on = parse_fail_on(f.get_ref()).map_err(|m| err(Some(f.span()), m))?;
        }
        // Rule IDs match case-insensitively, so one file can name the same
        // rule twice with different spellings (`CSL2001` and `csl2001`).
        // Which level wins would depend on iteration order, so the second
        // spelling is a configuration error naming both, instead of a
        // silently chosen level. A single key in any case, and a later
        // command-line override, behave exactly as before.
        let mut seen: BTreeMap<&'static str, String> = BTreeMap::new();
        for (id, level) in raw.rules.unwrap_or_default() {
            let rule = lookup_rule(id.get_ref()).map_err(|m| err(Some(id.span()), m))?;
            if let Some(first) = seen.get(rule.id) {
                return Err(err(
                    Some(id.span()),
                    format!(
                        "duplicate rule `{}`: `{first}` already sets {} in this file; \
                         keep one spelling per rule",
                        id.get_ref(),
                        rule.id
                    ),
                ));
            }
            seen.insert(rule.id, id.get_ref().clone());
            let level =
                parse_level(level.get_ref(), rule.id).map_err(|m| err(Some(level.span()), m))?;
            next.set_level(rule, level);
        }
        *self = next;
        Ok(())
    }

    /// Reads and applies the configuration file at `path`.
    pub fn apply_file(&mut self, path: &Path) -> Result<(), ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|e| ConfigError {
            path: Some(path.to_path_buf()),
            position: None,
            message: format!("cannot read configuration: {e}"),
        })?;
        self.apply_toml(&text, Some(path))
    }

    /// Applies a command-line setting such as `CSL2001=off`.
    pub fn apply_override(&mut self, setting: &str) -> Result<(), ConfigError> {
        let err = |message: String| ConfigError {
            path: None,
            position: None,
            message,
        };
        let (id, level) = setting.split_once('=').ok_or_else(|| {
            err(format!(
                "invalid rule setting `{setting}`; use RULE=LEVEL, such as CSL2001=off"
            ))
        })?;
        let rule = lookup_rule(id.trim()).map_err(err)?;
        let level = parse_level(level.trim(), rule.id).map_err(err)?;
        self.set_level(rule, level);
        Ok(())
    }

    /// Applies a command-line `--fail-on` value.
    pub fn apply_fail_on(&mut self, text: &str) -> Result<(), ConfigError> {
        self.fail_on = parse_fail_on(text).map_err(|message| ConfigError {
            path: None,
            position: None,
            message,
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str) -> Result<Settings, ConfigError> {
        let mut s = Settings::default();
        s.apply_toml(text, Some(Path::new("cubrid-sql-lint.toml")))?;
        Ok(s)
    }

    #[test]
    fn defaults() {
        let s = Settings::default();
        assert_eq!(s.level("CSL1001"), Some(RuleLevel::Error));
        assert_eq!(s.level("CSL2001"), Some(RuleLevel::Warning));
        assert_eq!(s.fail_on, Severity::Error);
    }

    #[test]
    fn file_sets_levels_and_threshold() {
        let s = apply("fail-on = \"warning\"\n[rules]\nCSL2001 = \"error\"\ncsl1001 = \"off\"\n")
            .unwrap();
        assert_eq!(s.level("CSL2001"), Some(RuleLevel::Error));
        assert_eq!(s.severity("CSL1001"), None);
        assert_eq!(s.fail_on, Severity::Warning);
    }

    #[test]
    fn unknown_key_has_a_location() {
        let e = apply("fail-on = \"error\"\nfial-on = \"x\"\n").unwrap_err();
        assert_eq!(e.position, Some(Position { line: 2, column: 1 }));
        assert!(
            e.message.contains("fial-on") && e.message.contains("valid keys"),
            "{e}"
        );
        assert!(
            e.to_string().starts_with("cubrid-sql-lint.toml:2:1: "),
            "{e}"
        );
    }

    #[test]
    fn unknown_rule_has_a_location_and_lists_known_rules() {
        let e = apply("[rules]\nCSL1001 = \"off\"\nCSL9999 = \"off\"\n").unwrap_err();
        assert_eq!(e.position, Some(Position { line: 3, column: 1 }));
        assert!(e.message.contains("unknown rule `CSL9999`"));
        assert!(e.message.contains("CSL1001, CSL2001"));
    }

    #[test]
    fn invalid_level_has_a_location() {
        let e = apply("[rules]\nCSL2001 = \"warn\"\n").unwrap_err();
        assert_eq!(
            e.position,
            Some(Position {
                line: 2,
                column: 11
            })
        );
        assert!(e.message.contains("\"error\", \"warning\" or \"off\""));
        let e = apply("[rules]\nCSL2001 = 1\n").unwrap_err();
        assert_eq!(e.position.map(|p| p.line), Some(2));
    }

    #[test]
    fn differently_cased_duplicate_rule_keys_are_an_error() {
        // Both orders, and even when the two levels agree: the file must
        // say each rule once, so the effective level never depends on
        // which spelling is applied last.
        for text in [
            "[rules]\nCSL2001 = \"error\"\ncsl2001 = \"off\"\n",
            "[rules]\ncsl2001 = \"off\"\nCSL2001 = \"error\"\n",
            "[rules]\nCSL2001 = \"off\"\nCsl2001 = \"off\"\n",
        ] {
            let e = apply(text).unwrap_err();
            assert!(e.message.contains("duplicate rule"), "{text}: {e}");
            assert!(e.message.contains("CSL2001"), "{text}: {e}");
            // The diagnostic points at one of the two spellings, whichever
            // is visited second; both are named in the message.
            assert!(
                matches!(e.position.map(|p| p.line), Some(2 | 3)),
                "{text}: {e}"
            );
        }
        // One key in any case still works, and a command-line override may
        // still replace the file's level for the same rule.
        let mut s = apply("[rules]\ncsl2001 = \"error\"\n").unwrap();
        assert_eq!(s.level("CSL2001"), Some(RuleLevel::Error));
        s.apply_override("CSL2001=off").unwrap();
        assert_eq!(s.level("CSL2001"), Some(RuleLevel::Off));
    }

    #[test]
    fn a_rejected_file_changes_nothing() {
        let mut customized = Settings::default();
        customized.apply_fail_on("warning").unwrap();
        customized.apply_override("CSL2001=off").unwrap();
        for (before, text, line, message) in [
            (
                Settings::default(),
                "fail-on = \"warning\"\n[rules]\nCSL1001 = \"off\"\nCSL9999 = \"error\"\n",
                4,
                "unknown rule `CSL9999`",
            ),
            (
                customized,
                "fail-on = \"error\"\n[rules]\nCSL1001 = \"off\"\nCSL2001 = \"warn\"\n",
                4,
                "\"error\", \"warning\" or \"off\"",
            ),
        ] {
            let mut s = before.clone();
            let e = s.apply_toml(text, None).unwrap_err();
            assert_eq!(s, before, "{text}");
            assert_eq!(e.position.map(|p| p.line), Some(line), "{e}");
            assert!(e.message.contains(message), "{e}");

            // A valid file still applies afterwards, to the keys it names.
            s.apply_toml("[rules]\nCSL1001 = \"warning\"\n", None)
                .unwrap();
            assert_eq!(s.level("CSL1001"), Some(RuleLevel::Warning));
            assert_eq!(s.level("CSL2001"), before.level("CSL2001"));
            assert_eq!(s.fail_on, before.fail_on);
        }
    }

    #[test]
    fn overrides_take_precedence_over_the_file() {
        let mut s = apply("fail-on = \"warning\"\n[rules]\nCSL2001 = \"error\"\n").unwrap();
        s.apply_override("CSL2001=off").unwrap();
        s.apply_fail_on("error").unwrap();
        assert_eq!(s.level("CSL2001"), Some(RuleLevel::Off));
        assert_eq!(s.level("CSL1001"), Some(RuleLevel::Error));
        assert_eq!(s.fail_on, Severity::Error);
        assert!(
            s.apply_override("CSL9=off")
                .unwrap_err()
                .message
                .contains("unknown rule")
        );
        assert!(
            s.apply_override("CSL2001")
                .unwrap_err()
                .message
                .contains("RULE=LEVEL")
        );
    }
}
