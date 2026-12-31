//! End-to-end checks of the command line: discovery, positions, output and
//! exit statuses.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cubrid_sql_lint::RULES;
use serde_json::Value;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("csl-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, rel: &str, contents: impl AsRef<[u8]>) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, contents).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cubrid-sql-lint"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn paths(doc: &Value) -> Vec<String> {
    doc["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn nested_directories_give_sorted_relative_paths() {
    let t = TempDir::new("nested");
    t.write("q/b.sql", "SELECT a FROM t;");
    t.write("q/a/z.SQL", "SELECT a FROM t;");
    t.write("q/a/y.sql", "SELECT a FROM t;");
    t.write("q/notes.txt", "DELETE FROM t");
    let out = run(&t.0, &["check", "q", "--format", "json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(paths(&json(&out)), ["q/a/y.sql", "q/a/z.SQL", "q/b.sql"]);
    let out = run(&t.0, &["check", "./q/", "--format", "json"]);
    assert_eq!(paths(&json(&out)), ["q/a/y.sql", "q/a/z.SQL", "q/b.sql"]);
    // A named file is analyzed whatever its extension; a repeat is analyzed once.
    let out = run(
        &t.0,
        &["check", "q/notes.txt", "q/b.sql", "q", "--format", "json"],
    );
    assert_eq!(
        paths(&json(&out)),
        ["q/notes.txt", "q/b.sql", "q/a/y.sql", "q/a/z.SQL"]
    );
}

#[test]
fn current_directory_paths_have_no_leading_dot_slash() {
    let t = TempDir::new("current-dir");
    t.write("q/a.sql", "DELETE FROM t;");
    // Traversing the current directory, with or without the slash, names
    // the file the same way naming it with a leading ./ does.
    for root in [".", "./"] {
        let out = run(&t.0, &["check", "--no-config", "--format", "json", root]);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert_eq!(paths(&json(&out)), ["q/a.sql"], "root {root}");
    }
    let out = run(
        &t.0,
        &["check", "--no-config", "--format", "json", "./q/a.sql"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert_eq!(paths(&json(&out)), ["q/a.sql"]);
    // The same file reached by traversal and by name in one invocation is
    // reported once, under the traversal name.
    let out = run(
        &t.0,
        &["check", "--no-config", "--format", "json", ".", "./q/a.sql"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert_eq!(paths(&json(&out)), ["q/a.sql"]);
    // Text output starts with the same path.
    let out = run(&t.0, &["check", "--no-config", "."]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("q/a.sql:1:1:"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[cfg(unix)]
#[test]
fn symlink_cycles_are_not_followed_twice() {
    let t = TempDir::new("links");
    t.write("q/b.sql", "SELECT a FROM t;");
    t.write("q/a/y.sql", "SELECT a FROM t;");
    std::os::unix::fs::symlink("..", t.0.join("q/a/loop")).unwrap();
    std::os::unix::fs::symlink("../b.sql", t.0.join("q/a/alias.sql")).unwrap();
    std::os::unix::fs::symlink("missing", t.0.join("q/a/dangling.txt")).unwrap();
    let out = run(&t.0, &["check", "q", "--format", "json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    // q/a/alias.sql reaches q/b.sql first, so q/b.sql is not repeated.
    assert_eq!(paths(&json(&out)), ["q/a/alias.sql", "q/a/y.sql"]);
}

// A FIFO named on the command line must be reported as a failed input
// (exit status 2) without being opened: opening one for reading would block
// until a writer appears. Ordinary files named alongside it still run.
#[cfg(unix)]
#[test]
fn a_named_fifo_is_a_failed_input_not_a_file_to_read() {
    let t = TempDir::new("fifo");
    t.write("clean.sql", "SELECT a FROM t WHERE id = 1;");
    let fifo = t.0.join("pipe.sql");
    let status = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(status.success(), "mkfifo failed: {status}");
    let out = run(
        &t.0,
        &["check", "pipe.sql", "clean.sql", "--format", "json"],
    );
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(stderr(&out).contains("pipe.sql"), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("not a regular file"),
        "{}",
        stderr(&out)
    );
    let doc = json(&out);
    assert_eq!(doc["failures"][0]["path"], "pipe.sql");
    assert_eq!(paths(&doc), ["clean.sql"]);
}

#[test]
fn crlf_and_multibyte_columns_are_one_based_scalars() {
    let t = TempDir::new("columns");
    t.write(
        "a.sql",
        "SELECT 1;\r\n-- 주석\r\nSELECT '이름', * FROM 직원;\r\nDELETE FROM 직원\r\n",
    );
    let out = run(&t.0, &["check", "a.sql", "--format", "json"]);
    let doc = json(&out);
    let diags = doc["files"][0]["diagnostics"].as_array().unwrap();
    let star = &diags[0];
    assert_eq!(star["code"], "CSL2001");
    assert_eq!(
        star["span"]["start"],
        serde_json::json!({"line": 3, "column": 14})
    );
    assert_eq!(
        star["span"]["end"],
        serde_json::json!({"line": 3, "column": 15})
    );
    let delete = &diags[1];
    assert_eq!(delete["code"], "CSL1001");
    assert_eq!(
        delete["span"]["start"],
        serde_json::json!({"line": 4, "column": 1})
    );
    assert_eq!(
        delete["span"]["end"],
        serde_json::json!({"line": 4, "column": 15})
    );
    let src = std::fs::read_to_string(t.0.join("a.sql")).unwrap();
    let (bs, be) = (
        delete["span"]["byte_start"].as_u64().unwrap() as usize,
        delete["span"]["byte_end"].as_u64().unwrap() as usize,
    );
    assert_eq!(&src[bs..be], "DELETE FROM 직원");
    let text = run(&t.0, &["check", "a.sql"]);
    assert!(String::from_utf8_lossy(&text.stdout).contains("a.sql:3:14: warning[CSL2001]"));
}

#[test]
fn utf8_bom_is_excluded_from_columns_but_included_in_byte_offsets() {
    let t = TempDir::new("bom");
    let sql = "\u{feff}SELECT '별', * FROM t;";
    t.write("bom.sql", sql);

    let out = run(&t.0, &["check", "bom.sql", "--format", "json"]);
    let doc = json(&out);
    let diagnostics = doc["files"][0]["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "CSL2001");

    let span = &diagnostics[0]["span"];
    assert_eq!(span["start"], serde_json::json!({"line": 1, "column": 13}));
    assert_eq!(span["end"], serde_json::json!({"line": 1, "column": 14}));
    let start = span["byte_start"].as_u64().unwrap() as usize;
    let end = span["byte_end"].as_u64().unwrap() as usize;
    assert_eq!(&sql.as_bytes()[start..end], b"*");
}

#[test]
fn json_output_has_stable_fields() {
    let t = TempDir::new("json");
    t.write("a.sql", "DELETE FROM t");
    let out = run(&t.0, &["check", "a.sql", "--format", "json"]);
    assert_eq!(code(&out), 1);
    let doc = json(&out);
    assert_eq!(doc["format_version"], 1);
    assert_eq!(doc["tool"]["name"], "cubrid-sql-lint");
    assert_eq!(doc["exit_code"], 1);
    assert_eq!(doc["summary"]["errors"], 1);
    let d = &doc["files"][0]["diagnostics"][0];
    for key in [
        "code", "rule", "category", "severity", "message", "remedy", "span",
    ] {
        assert!(!d[key].is_null(), "missing {key}");
    }
    assert_eq!(d["rule"], "unqualified-dml");
    // The next action goes to standard error so standard output stays JSON.
    assert!(stderr(&out).contains("Fix the findings"));
}

#[test]
fn next_step_for_syntax_errors_is_to_correct_the_sql() {
    let t = TempDir::new("next-step");
    t.write("syntax.sql", "SELECT a FROM;");
    t.write("mixed.sql", "SELECT a FROM;\nDELETE FROM t;");
    t.write("finding.sql", "DELETE FROM t;");
    t.write("incomplete.sql", "CREATE TABLE t (id INT);");
    let correct = "Correct the SQL syntax errors above";
    let settings = "change rule levels and fail-on";
    let coverage = "outside the analyzed SQL subset";
    for (files, status, expected) in [
        (&["syntax.sql"][..], 1, correct),
        (&["mixed.sql"], 1, correct),
        (&["syntax.sql", "finding.sql"], 1, correct),
        (&["finding.sql"], 1, settings),
        (&["syntax.sql", "incomplete.sql"], 3, coverage),
        (
            &["syntax.sql", "missing.sql"],
            2,
            "Fix the unreadable inputs",
        ),
    ] {
        let text = run(&t.0, &[&["check", "--no-config"], files].concat());
        assert_eq!(code(&text), status, "{files:?}");
        let last = String::from_utf8_lossy(&text.stdout).into_owned();
        let last = last.lines().last().unwrap().to_string();
        assert!(last.contains(expected), "{files:?}: {last}");

        let args = [&["check", "--no-config", "--format", "json"], files].concat();
        let out = run(&t.0, &args);
        assert_eq!(code(&out), status, "{files:?}");
        assert_eq!(json(&out)["exit_code"], status, "{files:?}");
        let last = stderr(&out).lines().last().unwrap().to_string();
        assert!(last.contains(expected), "{files:?}: {last}");
    }
}

#[test]
fn exit_statuses() {
    let t = TempDir::new("exit");
    t.write("clean.sql", "SELECT a FROM t WHERE id = 1;");
    t.write("finding.sql", "DELETE FROM t;");
    t.write("warning.sql", "SELECT * FROM t;");
    t.write("syntax.sql", "SELECT a FROM;");
    t.write("incomplete.sql", "CREATE TABLE t (id INT);");
    t.write("latin1.sql", b"SELECT '\xe9' FROM t;");
    let c = |args: &[&str]| code(&run(&t.0, args));
    assert_eq!(c(&["check", "clean.sql"]), 0);
    assert_eq!(c(&["check", "warning.sql"]), 0);
    assert_eq!(c(&["check", "warning.sql", "--fail-on", "warning"]), 1);
    assert_eq!(c(&["check", "finding.sql"]), 1);
    assert_eq!(c(&["check", "syntax.sql"]), 1);
    assert_eq!(c(&["check", "incomplete.sql"]), 3);
    assert_eq!(c(&["check", "missing.sql"]), 2);
    assert_eq!(c(&["check", "latin1.sql"]), 2);
    assert_eq!(c(&["check"]), 2);
    assert_eq!(c(&["check", "clean.sql", "--format", "yaml"]), 2);
    // Precedence: 2, then 3, then 1.
    assert_eq!(c(&["check", "finding.sql", "incomplete.sql"]), 3);
    assert_eq!(
        c(&["check", "finding.sql", "incomplete.sql", "missing.sql"]),
        2
    );
    let out = run(
        &t.0,
        &["check", "latin1.sql", "clean.sql", "--format", "json"],
    );
    assert!(stderr(&out).contains("latin1.sql: file is not valid UTF-8"));
    let doc = json(&out);
    assert_eq!(doc["failures"][0]["path"], "latin1.sql");
    assert_eq!(paths(&doc), ["clean.sql"]);
}

#[test]
fn rules_lists_built_in_defaults_even_with_local_overrides() {
    let t = TempDir::new("rules");
    let plain = run(&t.0, &["rules"]);
    t.write("cubrid-sql-lint.toml", "[rules]\nCSL2001 = \"off\"\n");
    let configured = run(&t.0, &["rules"]);

    for out in [&plain, &configured] {
        assert_eq!(code(out), 0, "{}", stderr(out));
        assert!(out.stderr.is_empty(), "{}", stderr(out));
        let mut rows = std::str::from_utf8(&out.stdout).unwrap().lines();
        for rule in RULES {
            let row = rows.next().unwrap_or_else(|| panic!("missing {}", rule.id));
            let fields: Vec<_> = row.split_whitespace().take(3).collect();
            assert_eq!(fields, [rule.id, rule.name, rule.default_severity.as_str()]);
        }
        assert_eq!(rows.next(), None);
    }
}

#[test]
fn configuration_and_command_line_precedence() {
    let t = TempDir::new("config");
    t.write("a.sql", "SELECT * FROM t;");
    t.write("cubrid-sql-lint.toml", "[rules]\nCSL2001 = \"error\"\n");
    // The file in the working directory raises CSL2001 to an error.
    assert_eq!(code(&run(&t.0, &["check", "a.sql"])), 1);
    // An explicit --rule wins over the file.
    assert_eq!(
        code(&run(&t.0, &["check", "a.sql", "--rule", "CSL2001=off"])),
        0
    );
    // --no-config ignores the file: the default warning does not fail.
    assert_eq!(code(&run(&t.0, &["check", "a.sql", "--no-config"])), 0);
    // --fail-on wins over the file's fail-on.
    t.write("strict.toml", "fail-on = \"warning\"\n");
    assert_eq!(
        code(&run(&t.0, &["check", "a.sql", "--config", "strict.toml"])),
        1
    );
    assert_eq!(
        code(&run(
            &t.0,
            &[
                "check",
                "a.sql",
                "--config",
                "strict.toml",
                "--fail-on",
                "error"
            ]
        )),
        0
    );
}

#[test]
fn invalid_configuration_is_reported_with_its_location() {
    let t = TempDir::new("badconfig");
    t.write("a.sql", "SELECT a FROM t;");
    t.write(
        "cubrid-sql-lint.toml",
        "[rules]\nCSL1001 = \"error\"\nCSL0042 = \"off\"\n",
    );
    let out = run(&t.0, &["check", "a.sql", "--format", "json"]);
    assert_eq!(code(&out), 2);
    assert!(out.stdout.is_empty());
    let err = stderr(&out);
    assert!(
        err.contains("cubrid-sql-lint.toml:3:1: unknown rule `CSL0042`"),
        "{err}"
    );
    let out = run(
        &t.0,
        &["check", "a.sql", "--no-config", "--rule", "CSL1001=loud"],
    );
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("--rule: invalid level `loud`"));
}
