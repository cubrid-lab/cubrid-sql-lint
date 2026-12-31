# Configuration

Rules run at their default level unless a project configuration or an explicit setting changes it.

## Precedence

Lowest to highest:

1. Rule defaults from the [rule list](rules/README.md).
2. The project configuration file.
3. Explicit settings on the command line: `--rule ID=LEVEL` and `--fail-on` (see [CLI.md](CLI.md)).

Each layer changes only the rules and keys it names. Parser diagnostics (`CSL0001` to `CSL0003`) cannot be turned off, because they report what was not analyzed.

## Configuration file

The file is TOML. Rule identifiers are case-insensitive; keys and values are not. Each rule may appear once: `CSL2001` and `csl2001` in the same file are an error, even with the same level.

```toml
# cubrid-sql-lint.toml
fail-on = "error"      # "error" (default) or "warning"

[rules]
CSL1001 = "error"      # "error", "warning" or "off"
CSL2001 = "off"
```

| Key | Values | Meaning |
|---|---|---|
| `fail-on` | `"error"`, `"warning"` | Rule findings at or above this severity count as findings for the exit status |
| `[rules]` `<ID>` | `"error"`, `"warning"`, `"off"` | Severity of the rule, or `"off"` to disable it |

## Errors

An unknown key, an unknown rule identifier, a rule in two spellings or an invalid value stops the run before any file is analyzed. The message names the file, the one-based line and column, and what to write instead:

```text
cubrid-sql-lint.toml:3:1: unknown rule `CSL9999`; known rules: CSL1001, CSL2001
cubrid-sql-lint.toml:2:11: invalid level `warn` for rule CSL2001; use "error", "warning" or "off"
```

Library users apply the same layers with `Settings::apply_toml` or `Settings::apply_file`, then `Settings::apply_override("CSL2001=off")` and `Settings::apply_fail_on("warning")` for explicit settings, and pass the result to `lint_with`.
