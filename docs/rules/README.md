# Rules

Each rule has a stable identifier. Identifiers are never reused for a different check, and output, configuration and documentation use them.

| ID | Name | Default severity | Summary |
|---|---|---|---|
| [CSL1001](CSL1001.md) | `unqualified-dml` | error | UPDATE or DELETE without a WHERE clause affects every row |

Codes `CSL0001` to `CSL0003` belong to the parser and are described in [SQL_SUBSET.md](../SQL_SUBSET.md#diagnostic-codes). Rules run on every statement that parsed, including statements with incomplete coverage; they do not run on statements with a syntax error.
