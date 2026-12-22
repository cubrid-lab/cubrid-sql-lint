# Command line

```text
cubrid-sql-lint check [OPTIONS] <PATH>...
cubrid-sql-lint rules
```

`check` analyzes files and directories offline; it needs no database, driver or network. `rules` lists the rule identifiers, names and default levels.

| Option | Meaning |
|---|---|
| `--format text\|json` | Output format; `text` is the default. JSON is described in [OUTPUT.md](OUTPUT.md) |
| `--config FILE` | Use this [configuration file](CONFIGURATION.md) |
| `--no-config` | Ignore `./cubrid-sql-lint.toml` |
| `--rule ID=LEVEL` | Set a rule to `error`, `warning` or `off`; repeatable |
| `--fail-on error\|warning` | Lowest rule severity that fails the check |

Without `--config` or `--no-config`, `cubrid-sql-lint.toml` in the working directory is used when it exists. `--rule` and `--fail-on` take precedence over the configuration file, which takes precedence over rule defaults.

## Inputs

- A file named on the command line is analyzed whatever its extension.
- A directory is searched recursively for files with the extension `.sql` in any letter case.
- Entries are visited in byte order of their names, so the order is the same on every file system.
- Symbolic links are followed. A directory reached a second time, for example through a link cycle, is skipped; a file reached twice is analyzed once, under the first path.
- Reported paths start with the argument as given (without a leading `./`) and use `/` on every platform, so a relative argument gives stable relative paths.
- Files must be UTF-8. A leading byte order mark is ignored.

## Positions

Lines and columns are one-based. A line ends at LF; the CR of a CRLF pair belongs to the line ending. A column counts Unicode scalar values, so a three-byte Korean letter is one column. JSON output also gives half-open byte offsets into the file for integrations.

## Exit status

| Status | Meaning |
|---|---|
| 0 | Every input was fully analyzed and no rule finding reached `fail-on` |
| 1 | A syntax error, or a rule finding at or above `fail-on` |
| 2 | A usage error, an invalid configuration, or an input that could not be read (missing, unreadable or not UTF-8) |
| 3 | Some input is outside the [analyzed SQL subset](SQL_SUBSET.md) or over an analysis limit |

When several apply, the first of 2, 3, 1, 0 wins. Results go to standard output; operational errors and, for JSON output, the plain-text next step go to standard error. An invalid configuration stops the run before any file is analyzed. An unreadable input does not stop the other files from being analyzed.

## Text output

```text
queries/cleanup.sql:4:1: error[CSL1001] DELETE without a WHERE clause removes every row of orders
  help: Add a WHERE clause that selects the rows to remove. If removing every row is intended, state it with a condition such as WHERE 1 = 1, or use TRUNCATE in a reviewed migration.
1 file checked: 1 error, 0 warnings.
Fix the findings above, or change rule levels and fail-on in cubrid-sql-lint.toml.
```
