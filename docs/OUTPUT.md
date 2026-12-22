# JSON output

`cubrid-sql-lint check --format json` writes one JSON document to standard output. `format_version` changes when a field is removed, renamed or changes meaning; new fields can appear without a version change.

```json
{
  "format_version": 1,
  "tool": { "name": "cubrid-sql-lint", "version": "0.1.0" },
  "exit_code": 1,
  "summary": {
    "files": 1,
    "errors": 1,
    "warnings": 0,
    "incomplete_files": 0,
    "failed_inputs": 0
  },
  "files": [
    {
      "path": "queries/cleanup.sql",
      "coverage": "complete",
      "diagnostics": [
        {
          "code": "CSL1001",
          "rule": "unqualified-dml",
          "category": "rule",
          "severity": "error",
          "message": "DELETE without a WHERE clause removes every row of orders",
          "remedy": "Add a WHERE clause that selects the rows to remove. ...",
          "span": {
            "start": { "line": 4, "column": 1 },
            "end": { "line": 4, "column": 19 },
            "byte_start": 61,
            "byte_end": 79
          }
        }
      ]
    }
  ],
  "failures": []
}
```

| Field | Meaning |
|---|---|
| `exit_code` | The process exit status; see [CLI.md](CLI.md#exit-status) |
| `summary.errors`, `summary.warnings` | Diagnostics of each severity across all files |
| `summary.incomplete_files` | Files with at least one coverage diagnostic |
| `summary.failed_inputs` | Entries in `failures` |
| `files[].path` | Path as described in [CLI.md](CLI.md#inputs) |
| `files[].coverage` | `complete`, or `incomplete` when part of the file was not analyzed |
| `diagnostics[].code` | Stable identifier: `CSL0001` to `CSL0003` from the parser, rule IDs from the [rule list](rules/README.md) |
| `diagnostics[].rule` | Rule name, or `null` for parser diagnostics |
| `diagnostics[].category` | `syntax`, `coverage` or `rule` |
| `diagnostics[].severity` | `error` or `warning` |
| `diagnostics[].remedy` | What to do next, in plain text |
| `span.start`, `span.end` | One-based line and Unicode-scalar column; `end` is exclusive |
| `span.byte_start`, `span.byte_end` | Half-open byte range into the file |
| `failures[]` | Inputs that could not be read, with `path` and `message`; the same text goes to standard error |

Files appear in discovery order and diagnostics in source order.
