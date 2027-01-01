//! Recursive-descent parser for the verified CUBRID SQL subset.
//!
//! The input is split into statements at `;` tokens, so a semicolon inside a
//! string, quoted identifier or comment never ends a statement. Each statement
//! is parsed on its own: an error in one statement does not hide the others.
//!
//! Every statement ends in one of three states. *Analyzed* statements are
//! fully inside the subset. *Incomplete* statements contain a construct that
//! is valid CUBRID but outside the subset, or exceed an analysis limit; they
//! carry a coverage diagnostic and can never pass as fully analyzed. Statements
//! with a *syntax error* carry a ranged error at the point where analysis
//! stopped.

use crate::ast::*;
use crate::diagnostic::{Category, Diagnostic, Span};
use crate::lexer::{Sym, Token, TokenKind, tokenize};

/// Inputs larger than this are not analyzed.
pub const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
/// Deepest nesting of expressions and subqueries that is analyzed.
pub const MAX_NESTING: usize = 64;

/// The result of parsing one source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOutput {
    pub statements: Vec<ParsedStatement>,
    /// Syntax and coverage diagnostics, in source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl ParseOutput {
    /// True when every statement was analyzed and no diagnostic was raised.
    pub fn is_fully_analyzed(&self) -> bool {
        self.diagnostics.is_empty()
            && self
                .statements
                .iter()
                .all(|s| s.status == StatementStatus::Analyzed)
    }

    /// True when some input was not analyzed because it is outside the subset
    /// or exceeds a limit.
    pub fn has_incomplete_coverage(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.category == Category::Coverage)
    }

    pub fn has_syntax_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.category == Category::Syntax)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedStatement {
    /// From the first token to the last token, without the terminator.
    pub span: Span,
    pub status: StatementStatus,
    /// Present when the statement parsed, including incomplete statements
    /// whose unsupported parts are replaced by placeholder nodes.
    pub ast: Option<Statement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementStatus {
    Analyzed,
    Incomplete,
    SyntaxError,
}

/// Parses `source` into statements and diagnostics. Never panics on input.
pub fn parse(source: &str) -> ParseOutput {
    let mut out = ParseOutput {
        statements: Vec::new(),
        diagnostics: Vec::new(),
    };
    if source.len() > MAX_INPUT_BYTES {
        out.diagnostics.push(Diagnostic::limit(
            Span::empty(0),
            format!(
                "input is {} bytes; inputs over {} bytes are not analyzed",
                source.len(),
                MAX_INPUT_BYTES
            ),
        ));
        return out;
    }
    let tokens = tokenize(source);
    let mut start = 0;
    for (i, tok) in tokens.iter().enumerate() {
        if tok.kind == TokenKind::Sym(Sym::Semicolon) {
            parse_segment(source, &tokens[start..i], Some(tok.span), &mut out);
            start = i + 1;
        }
    }
    parse_segment(source, &tokens[start..], None, &mut out);
    out
}

fn parse_segment(src: &str, toks: &[Token], terminator: Option<Span>, out: &mut ParseOutput) {
    let (Some(first), Some(last)) = (toks.first(), toks.last()) else {
        return;
    };
    let span = first.span.to(last.span);
    if let Some((tok, msg)) = toks.iter().find_map(|t| match &t.kind {
        TokenKind::Error(m) => Some((t, m)),
        _ => None,
    }) {
        out.diagnostics
            .push(Diagnostic::syntax(tok.span, msg.clone()));
        out.statements.push(ParsedStatement {
            span,
            status: StatementStatus::SyntaxError,
            ast: None,
        });
        return;
    }
    let end = terminator.unwrap_or(Span::empty(src.len()));
    let mut p = Parser {
        src,
        toks,
        pos: 0,
        end,
        depth: 0,
        unsupported: Vec::new(),
    };
    let result = p.statement();
    let mut diags = std::mem::take(&mut p.unsupported);
    let (status, ast) = match result {
        Ok(Some(stmt)) if diags.is_empty() => (StatementStatus::Analyzed, Some(stmt)),
        Ok(Some(stmt)) => (StatementStatus::Incomplete, Some(stmt)),
        Ok(None) => (StatementStatus::Incomplete, None),
        Err(d) => {
            let status = if d.category == Category::Syntax {
                StatementStatus::SyntaxError
            } else {
                StatementStatus::Incomplete
            };
            diags.push(d);
            (status, None)
        }
    };
    diags.sort_by_key(|d| d.span);
    out.diagnostics.extend(diags);
    out.statements.push(ParsedStatement { span, status, ast });
}

type PResult<T> = Result<T, Diagnostic>;

/// Binding strength of expression operators, loosest first.
mod prec {
    pub const OR: u8 = 1;
    pub const XOR: u8 = 2;
    pub const AND: u8 = 3;
    pub const NOT: u8 = 4;
    pub const PREDICATE: u8 = 5;
    pub const BIT_OR: u8 = 6;
    pub const BIT_AND: u8 = 7;
    pub const SHIFT: u8 = 8;
    pub const ADD: u8 = 9;
    pub const MUL: u8 = 10;
    pub const BIT_XOR: u8 = 11;
}

/// Words that end a clause, so they cannot be implicit aliases or names.
const RESERVED: &[&str] = &[
    "ALL",
    "AND",
    "AS",
    "ASC",
    "BETWEEN",
    "BY",
    "CASE",
    "CONNECT",
    "CROSS",
    "DELETE",
    "DESC",
    "DIFFERENCE",
    "DISTINCT",
    "ELSE",
    "END",
    "ESCAPE",
    "EXCEPT",
    "EXISTS",
    "FOR",
    "FROM",
    "FULL",
    "GROUP",
    "HAVING",
    "IN",
    "INNER",
    "INSERT",
    "INTERSECT",
    "INTO",
    "IS",
    "JOIN",
    "LEFT",
    "LIKE",
    "LIMIT",
    "MINUS",
    "NATURAL",
    "NOT",
    "OFFSET",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "OVER",
    "REGEXP",
    "RIGHT",
    "RLIKE",
    "SELECT",
    "SET",
    "START",
    "THEN",
    "UNION",
    "UPDATE",
    "USING",
    "VALUES",
    "WHEN",
    "WHERE",
    "WITH",
    "XOR",
    "COLLATE",
];

const TYPED_LITERALS: &[&str] = &[
    "DATE",
    "TIME",
    "DATETIME",
    "TIMESTAMP",
    "DATETIMETZ",
    "DATETIMELTZ",
    "TIMESTAMPTZ",
    "TIMESTAMPLTZ",
    "JSON",
];

/// Reserved words that are also function names when followed by `(`.
const FUNCTION_KEYWORDS: &[&str] = &["LEFT", "RIGHT", "INSERT", "VALUES", "SET"];

/// Collection containment operators.
const CONTAINMENT_OPS: &[&str] = &[
    "SETEQ",
    "SETNEQ",
    "SUBSET",
    "SUBSETEQ",
    "SUPERSET",
    "SUPERSETEQ",
];

/// Words that continue a query after a parenthesized operand.
const AFTER_SET_OPERAND: &[&str] = &[
    "UNION",
    "INTERSECT",
    "DIFFERENCE",
    "EXCEPT",
    "MINUS",
    "ORDER",
    "LIMIT",
    "FOR",
];

/// Words inside a function's parentheses that signal special argument syntax
/// (`TRIM(BOTH ...)`, `EXTRACT(... FROM ...)`, `GROUP_CONCAT(... SEPARATOR ...)`).
/// `IN` is special only in `POSITION(... IN ...)`; elsewhere it is the operator.
const SPECIAL_ARG_WORDS: &[&str] = &[
    "FROM",
    "FOR",
    "AS",
    "USING",
    "ORDER",
    "SEPARATOR",
    "BOTH",
    "LEADING",
    "TRAILING",
];

struct Parser<'s, 't> {
    src: &'s str,
    toks: &'t [Token],
    pos: usize,
    /// Where "end of statement" errors point: the terminator, or an empty
    /// range at the end of the input.
    end: Span,
    depth: usize,
    unsupported: Vec<Diagnostic>,
}

impl<'s, 't> Parser<'s, 't> {
    // --- Token helpers -------------------------------------------------------

    fn peek(&self) -> Option<&'t Token> {
        self.toks.get(self.pos)
    }

    fn peek_nth(&self, n: usize) -> Option<&'t Token> {
        self.toks.get(self.pos + n)
    }

    fn here(&self) -> Span {
        self.peek().map_or(self.end, |t| t.span)
    }

    fn prev_end(&self) -> usize {
        if self.pos == 0 {
            self.here().start
        } else {
            self.toks[self.pos - 1].span.end
        }
    }

    fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.prev_end().max(start))
    }

    fn advance(&mut self) -> Option<&'t Token> {
        let t = self.peek();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }

    fn word_at(&self, n: usize, kw: &str) -> bool {
        self.peek_nth(n).is_some_and(|t| t.is_word(self.src, kw))
    }

    fn at_word(&self, kw: &str) -> bool {
        self.word_at(0, kw)
    }

    fn at_any_word(&self, kws: &[&str]) -> bool {
        kws.iter().any(|k| self.at_word(k))
    }

    fn eat_word(&mut self, kw: &str) -> Option<Span> {
        if self.at_word(kw) {
            self.advance().map(|t| t.span)
        } else {
            None
        }
    }

    fn expect_word(&mut self, kw: &str) -> PResult<Span> {
        self.eat_word(kw).ok_or_else(|| self.expected(kw))
    }

    fn sym_at(&self, n: usize, s: Sym) -> bool {
        self.peek_nth(n)
            .is_some_and(|t| t.kind == TokenKind::Sym(s))
    }

    fn at_sym(&self, s: Sym) -> bool {
        self.sym_at(0, s)
    }

    fn eat_sym(&mut self, s: Sym) -> Option<Span> {
        if self.at_sym(s) {
            self.advance().map(|t| t.span)
        } else {
            None
        }
    }

    fn expect_sym(&mut self, s: Sym, what: &str) -> PResult<Span> {
        self.eat_sym(s).ok_or_else(|| self.expected(what))
    }

    fn found(&self) -> String {
        match self.peek() {
            Some(t) => format!("'{}'", t.span.text(self.src)),
            None if self.end.is_empty() => "end of input".to_string(),
            None => "end of statement".to_string(),
        }
    }

    fn expected(&self, what: &str) -> Diagnostic {
        Diagnostic::syntax(
            self.here(),
            format!("expected {what}, found {}", self.found()),
        )
    }

    fn is_reserved(&self, t: &Token) -> bool {
        t.kind == TokenKind::Word && RESERVED.iter().any(|k| t.is_word(self.src, k))
    }

    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        if self.depth >= MAX_NESTING {
            return Err(Diagnostic::limit(
                self.here(),
                format!("nesting deeper than {MAX_NESTING} levels is not analyzed"),
            ));
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    /// Records `span` as unsupported.
    fn unsupported(&mut self, span: Span, what: &str) {
        self.unsupported.push(Diagnostic::unsupported(span, what));
    }

    /// Skips a balanced group starting at the open bracket at token index
    /// `from` and returns the index of the token after the matching close, or
    /// `None` if the group is not closed in this statement.
    fn balanced_end(&self, from: usize, open: Sym, close: Sym) -> Option<usize> {
        let mut depth = 0usize;
        for (i, t) in self.toks.iter().enumerate().skip(from) {
            if t.kind == TokenKind::Sym(open) {
                depth += 1;
            } else if t.kind == TokenKind::Sym(close) {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
        }
        None
    }

    fn skip_balanced(&mut self, open: Sym, close: Sym, what: &str) -> PResult<()> {
        match self.balanced_end(self.pos, open, close) {
            Some(end) => {
                self.pos = end;
                Ok(())
            }
            None => Err(Diagnostic::syntax(self.here(), format!("unclosed {what}"))),
        }
    }

    // --- Names ---------------------------------------------------------------

    fn ident(&mut self, what: &str) -> PResult<Ident> {
        match self.peek() {
            Some(t) if t.kind == TokenKind::QuotedIdent => {
                self.pos += 1;
                let text = t.span.text(self.src);
                Ok(Ident {
                    value: text[1..text.len() - 1].to_string(),
                    quoted: true,
                    span: t.span,
                })
            }
            Some(t) if t.kind == TokenKind::Word && !self.is_reserved(t) => {
                self.pos += 1;
                Ok(Ident {
                    value: t.span.text(self.src).to_string(),
                    quoted: false,
                    span: t.span,
                })
            }
            _ => Err(self.expected(what)),
        }
    }

    fn at_ident(&self) -> bool {
        self.peek().is_some_and(|t| {
            t.kind == TokenKind::QuotedIdent || (t.kind == TokenKind::Word && !self.is_reserved(t))
        })
    }

    /// A name part after a dot may be a reserved word (`t.int` in CUBRID 10+).
    fn ident_after_dot(&mut self) -> PResult<Ident> {
        match self.peek() {
            Some(t) if t.kind == TokenKind::Word => {
                self.pos += 1;
                Ok(Ident {
                    value: t.span.text(self.src).to_string(),
                    quoted: false,
                    span: t.span,
                })
            }
            _ => self.ident("a name after '.'"),
        }
    }

    fn object_name(&mut self, what: &str) -> PResult<ObjectName> {
        let first = self.ident(what)?;
        let start = first.span.start;
        let mut parts = vec![first];
        while self.at_sym(Sym::Dot) && !self.sym_at(1, Sym::Star) {
            self.pos += 1;
            parts.push(self.ident_after_dot()?);
        }
        Ok(ObjectName {
            parts,
            span: self.span_from(start),
        })
    }

    fn alias(&mut self) -> PResult<Option<Ident>> {
        if self.eat_word("AS").is_some() {
            return self.ident("an alias after AS").map(Some);
        }
        // `SELECT ... TO :var` stores results in host variables.
        let host_target =
            self.at_word("TO") && self.peek_nth(1).is_some_and(|t| t.kind == TokenKind::Param);
        if self.at_ident() && !host_target {
            self.ident("an alias").map(Some)
        } else {
            Ok(None)
        }
    }

    // --- Statements ----------------------------------------------------------

    fn statement(&mut self) -> PResult<Option<Statement>> {
        let first = self.peek().expect("segment is not empty");
        let start = first.span.start;
        let kind = if first.is_word(self.src, "SELECT") || first.kind == TokenKind::Sym(Sym::LParen)
        {
            StatementKind::Query(Box::new(self.query()?))
        } else if first.is_word(self.src, "INSERT") {
            StatementKind::Insert(Box::new(self.insert()?))
        } else if first.is_word(self.src, "UPDATE") && !self.word_at(1, "STATISTICS") {
            StatementKind::Update(Box::new(self.update()?))
        } else if first.is_word(self.src, "DELETE") {
            StatementKind::Delete(Box::new(self.delete()?))
        } else if first.kind == TokenKind::Word {
            let word = first.span.text(self.src).to_ascii_uppercase();
            self.unsupported(first.span, &format!("a statement starting with {word}"));
            return Ok(None);
        } else {
            return Err(self.expected("a statement"));
        };
        if !self.at_end() {
            return Err(self.expected("end of statement"));
        }
        Ok(Some(Statement {
            kind,
            span: self.span_from(start),
        }))
    }

    fn query(&mut self) -> PResult<Query> {
        self.nested(|p| {
            let start = p.here().start;
            let mut body = p.set_operand()?;
            loop {
                let op = if p.eat_word("UNION").is_some() {
                    SetOperator::Union
                } else if p.eat_word("INTERSECT").is_some() {
                    SetOperator::Intersect
                } else if p.eat_word("DIFFERENCE").is_some()
                    || p.eat_word("EXCEPT").is_some()
                    || p.eat_word("MINUS").is_some()
                {
                    SetOperator::Difference
                } else {
                    break;
                };
                let all = p.eat_word("ALL").is_some();
                if !all {
                    p.eat_word("DISTINCT");
                }
                let right = p.set_operand()?;
                body = SetExpr::SetOperation {
                    op,
                    all,
                    left: Box::new(body),
                    right: Box::new(right),
                };
            }
            let order_by = p.order_by()?;
            let limit = p.limit()?;
            let mut for_update = false;
            if p.at_word("FOR") && p.word_at(1, "UPDATE") {
                p.pos += 2;
                for_update = true;
                if p.eat_word("OF").is_some() {
                    p.object_name("a table name after FOR UPDATE OF")?;
                    while p.eat_sym(Sym::Comma).is_some() {
                        p.object_name("a table name")?;
                    }
                }
            }
            Ok(Query {
                body,
                order_by,
                limit,
                for_update,
                span: p.span_from(start),
            })
        })
    }

    fn set_operand(&mut self) -> PResult<SetExpr> {
        if self.at_sym(Sym::LParen) {
            self.pos += 1;
            let q = self.query()?;
            self.expect_sym(Sym::RParen, "')'")?;
            return Ok(SetExpr::Query(Box::new(q)));
        }
        Ok(SetExpr::Select(Box::new(self.select()?)))
    }

    fn select(&mut self) -> PResult<Select> {
        let start = self.expect_word("SELECT")?.start;
        let mut distinct = false;
        if self.eat_word("ALL").is_none()
            && (self.eat_word("DISTINCT").is_some()
                || self.eat_word("DISTINCTROW").is_some()
                || self.eat_word("UNIQUE").is_some())
        {
            distinct = true;
        }
        let mut items = vec![self.select_item()?];
        while self.eat_sym(Sym::Comma).is_some() {
            items.push(self.select_item()?);
        }
        if self.at_word("INTO")
            || (self.at_word("TO") && self.peek_nth(1).is_some_and(|t| t.kind == TokenKind::Param))
        {
            let s = self.here().start;
            while !self.at_end() && !self.at_any_word(&["FROM", "WHERE", "UNION", "ORDER", "LIMIT"])
            {
                self.pos += 1;
            }
            let span = self.span_from(s);
            self.unsupported(span, "SELECT ... INTO");
        }
        let mut from = Vec::new();
        if self.eat_word("FROM").is_some() {
            from = self.table_refs()?;
        }
        let selection = self.where_clause()?;
        let (mut start_with, mut connect_by) = (None, None);
        loop {
            if start_with.is_none() && self.at_word("START") && self.word_at(1, "WITH") {
                self.pos += 2;
                start_with = Some(self.expr()?);
            } else if connect_by.is_none() && self.at_word("CONNECT") && self.word_at(1, "BY") {
                self.pos += 2;
                self.eat_word("NOCYCLE");
                connect_by = Some(self.expr()?);
            } else {
                break;
            }
        }
        let mut group_by = Vec::new();
        if self.at_word("GROUP") {
            self.pos += 1;
            self.expect_word("BY")?;
            loop {
                group_by.push(self.expr()?);
                if self.eat_word("ASC").is_none() {
                    self.eat_word("DESC");
                }
                if self.eat_sym(Sym::Comma).is_none() {
                    break;
                }
            }
            if self.at_word("WITH") && self.word_at(1, "ROLLUP") {
                self.pos += 2;
            }
        }
        let having = if self.eat_word("HAVING").is_some() {
            Some(self.expr()?)
        } else {
            None
        };
        if self.at_word("USING") && self.word_at(1, "INDEX") {
            let s = self.here().start;
            self.pos += 2;
            while !self.at_end()
                && !self.at_sym(Sym::RParen)
                && !self.at_any_word(&[
                    "ORDER",
                    "LIMIT",
                    "FOR",
                    "UNION",
                    "INTERSECT",
                    "DIFFERENCE",
                    "EXCEPT",
                    "MINUS",
                ])
            {
                self.pos += 1;
            }
            let span = self.span_from(s);
            self.unsupported(span, "USING INDEX");
        }
        Ok(Select {
            distinct,
            items,
            from,
            selection,
            start_with,
            connect_by,
            group_by,
            having,
            span: self.span_from(start),
        })
    }

    /// Detects `name(.name)*.*` at the current position.
    fn qualified_wildcard_len(&self) -> Option<usize> {
        let mut i = 0;
        loop {
            let t = self.peek_nth(i)?;
            if !matches!(t.kind, TokenKind::Word | TokenKind::QuotedIdent)
                || !self.sym_at(i + 1, Sym::Dot)
            {
                return None;
            }
            if self.sym_at(i + 2, Sym::Star) {
                return Some(i + 3);
            }
            i += 2;
        }
    }

    fn select_item(&mut self) -> PResult<SelectItem> {
        if let Some(span) = self.eat_sym(Sym::Star) {
            return Ok(SelectItem::Wildcard {
                qualifier: None,
                span,
            });
        }
        if let Some(len) = self.qualified_wildcard_len() {
            let start = self.here().start;
            let qualifier = self.object_name("a table name")?;
            debug_assert!(self.at_sym(Sym::Dot));
            self.pos += 2;
            debug_assert_eq!(len % 2, 1);
            return Ok(SelectItem::Wildcard {
                qualifier: Some(qualifier),
                span: self.span_from(start),
            });
        }
        let expr = self.expr()?;
        let alias = self.alias()?;
        Ok(SelectItem::Expr { expr, alias })
    }

    fn where_clause(&mut self) -> PResult<Option<Expr>> {
        if self.eat_word("WHERE").is_some() {
            self.expr().map(Some)
        } else {
            Ok(None)
        }
    }

    fn order_by(&mut self) -> PResult<Vec<OrderItem>> {
        let mut items = Vec::new();
        if self.at_word("ORDER") && self.word_at(1, "BY") {
            self.pos += 2;
        } else if self.at_word("ORDER") && self.word_at(1, "SIBLINGS") && self.word_at(2, "BY") {
            self.pos += 3;
        } else {
            return Ok(items);
        }
        loop {
            let expr = self.expr()?;
            let descending = if self.eat_word("DESC").is_some() {
                true
            } else {
                self.eat_word("ASC");
                false
            };
            if self.at_word("NULLS") {
                self.pos += 1;
                if self.eat_word("FIRST").is_none() {
                    self.expect_word("LAST")?;
                }
            }
            items.push(OrderItem { expr, descending });
            if self.eat_sym(Sym::Comma).is_none() {
                return Ok(items);
            }
        }
    }

    fn limit(&mut self) -> PResult<Option<Limit>> {
        let Some(kw) = self.eat_word("LIMIT") else {
            return Ok(None);
        };
        let first = self.expr()?;
        let (offset, count) = if self.eat_sym(Sym::Comma).is_some() {
            (Some(first), self.expr()?)
        } else if self.eat_word("OFFSET").is_some() {
            let off = self.expr()?;
            (Some(off), first)
        } else {
            (None, first)
        };
        Ok(Some(Limit {
            offset,
            count,
            span: self.span_from(kw.start),
        }))
    }

    fn table_refs(&mut self) -> PResult<Vec<TableRef>> {
        let mut refs = vec![self.table_ref()?];
        while self.eat_sym(Sym::Comma).is_some() {
            refs.push(self.table_ref()?);
        }
        Ok(refs)
    }

    fn join_kind(&mut self) -> Option<JoinKind> {
        let save = self.pos;
        let kind = if self.eat_word("JOIN").is_some() {
            return Some(JoinKind::Inner);
        } else if self.eat_word("INNER").is_some() {
            JoinKind::Inner
        } else if self.eat_word("LEFT").is_some() {
            self.eat_word("OUTER");
            JoinKind::Left
        } else if self.eat_word("RIGHT").is_some() {
            self.eat_word("OUTER");
            JoinKind::Right
        } else if self.eat_word("CROSS").is_some() {
            JoinKind::Cross
        } else if self.eat_word("NATURAL").is_some() {
            if self.eat_word("LEFT").is_some() || self.eat_word("RIGHT").is_some() {
                self.eat_word("OUTER");
            }
            JoinKind::Natural
        } else {
            return None;
        };
        if self.eat_word("JOIN").is_some() {
            Some(kind)
        } else {
            self.pos = save;
            None
        }
    }

    fn table_ref(&mut self) -> PResult<TableRef> {
        self.nested(|p| {
            let start = p.here().start;
            let mut left = p.table_factor()?;
            loop {
                let save = p.pos;
                let Some(kind) = p.join_kind() else {
                    if p.at_any_word(&["INNER", "LEFT", "RIGHT", "CROSS", "NATURAL"]) {
                        p.pos = save;
                        return Err(p.expected("JOIN"));
                    }
                    break;
                };
                let right = p.table_factor()?;
                let on = if matches!(kind, JoinKind::Cross | JoinKind::Natural) {
                    None
                } else if p.eat_word("ON").is_some() {
                    Some(p.expr()?)
                } else if p.at_word("USING") && p.sym_at(1, Sym::LParen) {
                    let s = p.here().start;
                    p.pos += 1;
                    p.skip_balanced(Sym::LParen, Sym::RParen, "USING column list")?;
                    let span = p.span_from(s);
                    p.unsupported(span, "JOIN ... USING");
                    None
                } else {
                    None
                };
                left = TableRef::Join {
                    left: Box::new(left),
                    right: Box::new(right),
                    kind,
                    on,
                    span: p.span_from(start),
                };
            }
            Ok(left)
        })
    }

    fn table_factor(&mut self) -> PResult<TableRef> {
        let start = self.here().start;
        if self.at_sym(Sym::LParen) {
            if self.word_at(1, "SELECT") || self.sym_at(1, Sym::LParen) {
                self.pos += 1;
                let query = self.query()?;
                self.expect_sym(Sym::RParen, "')'")?;
                let alias = self.alias_with_columns()?;
                return Ok(TableRef::Derived {
                    query: Box::new(query),
                    alias,
                    span: self.span_from(start),
                });
            }
            if self.word_at(1, "VALUES") {
                self.skip_balanced(Sym::LParen, Sym::RParen, "VALUES list")?;
                let span = self.span_from(start);
                self.unsupported(span, "a VALUES table in FROM");
                let alias = self.alias_with_columns()?;
                let name = ObjectName {
                    parts: Vec::new(),
                    span,
                };
                return Ok(TableRef::Named {
                    name,
                    alias,
                    span: self.span_from(start),
                });
            }
            self.pos += 1;
            let inner = self.table_ref()?;
            self.expect_sym(Sym::RParen, "')'")?;
            return Ok(inner);
        }
        if self.at_any_word(&["ONLY", "CLASS"])
            || (self.at_word("ALL") && self.at_ident_at(1))
            || (self.at_word("TABLE") && self.sym_at(1, Sym::LParen))
        {
            // Inheritance and metaclass specs: skip to the end of this table spec.
            let s = self.here().start;
            let word = self.here().text(self.src).to_ascii_uppercase();
            self.pos += 1;
            if self.at_sym(Sym::LParen) {
                self.skip_balanced(Sym::LParen, Sym::RParen, "TABLE expression")?;
            } else {
                self.object_name("a table name")?;
                if self.eat_word("EXCEPT").is_some() {
                    if self.at_sym(Sym::LParen) {
                        self.skip_balanced(Sym::LParen, Sym::RParen, "EXCEPT list")?;
                    } else {
                        self.object_name("a table name")?;
                    }
                }
            }
            let span = self.span_from(s);
            self.unsupported(span, &format!("the {word} table specification"));
            let alias = self.alias()?;
            let name = ObjectName {
                parts: Vec::new(),
                span,
            };
            return Ok(TableRef::Named {
                name,
                alias,
                span: self.span_from(start),
            });
        }
        let name = self.object_name("a table name")?;
        if self.at_sym(Sym::LParen) {
            // A table function such as DBLINK(...) AS t(col type, ...).
            self.skip_balanced(Sym::LParen, Sym::RParen, "table function arguments")?;
            let span = self.span_from(start);
            let what = format!(
                "the table function {}",
                name.span.text(self.src).to_ascii_uppercase()
            );
            self.unsupported(span, &what);
            let alias = self.alias()?;
            if self.at_sym(Sym::LParen) {
                self.skip_balanced(Sym::LParen, Sym::RParen, "column definitions")?;
            }
            return Ok(TableRef::Named {
                name,
                alias,
                span: self.span_from(start),
            });
        }
        self.remote_suffix()?;
        let alias = self.alias()?;
        Ok(TableRef::Named {
            name,
            alias,
            span: self.span_from(start),
        })
    }

    /// An alias with an optional column alias list: `AS t(a, b)`.
    fn alias_with_columns(&mut self) -> PResult<Option<Ident>> {
        let alias = self.alias()?;
        if alias.is_some() && self.at_sym(Sym::LParen) {
            self.pos += 1;
            loop {
                self.ident("a column alias")?;
                if self.eat_sym(Sym::Comma).is_none() {
                    break;
                }
            }
            self.expect_sym(Sym::RParen, "')'")?;
        }
        Ok(alias)
    }

    fn at_ident_at(&self, n: usize) -> bool {
        self.peek_nth(n)
            .is_some_and(|t| matches!(t.kind, TokenKind::Word | TokenKind::QuotedIdent))
    }

    /// `@server` or `@schema.server` after a table name (dblink).
    fn remote_suffix(&mut self) -> PResult<()> {
        if let Some(at) = self.eat_sym(Sym::At) {
            self.object_name("a server name after '@'")?;
            let span = self.span_from(at.start);
            self.unsupported(span, "a remote (dblink) table");
        }
        Ok(())
    }

    fn assignments(&mut self) -> PResult<Vec<Assignment>> {
        let mut out = Vec::new();
        loop {
            let column = self.object_name("a column name")?;
            self.expect_sym(Sym::Eq, "'='")?;
            let value = self.expr()?;
            out.push(Assignment { column, value });
            if self.eat_sym(Sym::Comma).is_none() {
                return Ok(out);
            }
        }
    }

    fn update(&mut self) -> PResult<Update> {
        let keyword = self.expect_word("UPDATE")?;
        let tables = self.table_refs()?;
        self.expect_word("SET")?;
        let assignments = self.assignments()?;
        let selection = self.where_clause()?;
        let order_by = self.order_by()?;
        let limit = self.limit()?;
        Ok(Update {
            keyword,
            tables,
            assignments,
            selection,
            order_by,
            limit,
            span: self.span_from(keyword.start),
        })
    }

    /// One DELETE target: a table name with an optional alias, or `alias.*`.
    fn delete_target(&mut self) -> PResult<TableRef> {
        let start = self.here().start;
        let name = self.object_name("a table name")?;
        if self.at_sym(Sym::Dot) && self.sym_at(1, Sym::Star) {
            self.pos += 2;
        }
        self.remote_suffix()?;
        let alias = if self.at_word("WHERE")
            || self.at_word("LIMIT")
            || self.at_word("USING")
            || self.at_word("FROM")
        {
            None
        } else {
            self.alias()?
        };
        Ok(TableRef::Named {
            name,
            alias,
            span: self.span_from(start),
        })
    }

    fn delete(&mut self) -> PResult<Delete> {
        let keyword = self.expect_word("DELETE")?;
        let had_from = self.eat_word("FROM").is_some();
        let mut targets = vec![self.delete_target()?];
        while self.eat_sym(Sym::Comma).is_some() {
            targets.push(self.delete_target()?);
        }
        let follows = if had_from { "USING" } else { "FROM" };
        let from = if self.eat_word(follows).is_some() {
            self.table_refs()?
        } else {
            Vec::new()
        };
        if from.is_empty() && targets.len() > 1 {
            let span = targets[1].span();
            return Err(Diagnostic::syntax(
                span,
                "a DELETE with several targets needs a FROM or USING clause",
            ));
        }
        let selection = self.where_clause()?;
        let limit = self.limit()?;
        Ok(Delete {
            keyword,
            targets,
            from,
            selection,
            limit,
            span: self.span_from(keyword.start),
        })
    }

    fn insert(&mut self) -> PResult<Insert> {
        let start = self.expect_word("INSERT")?.start;
        self.eat_word("INTO");
        let table = self.object_name("a table name")?;
        self.remote_suffix()?;
        let mut columns = Vec::new();
        if self.at_sym(Sym::LParen) && !self.word_at(1, "SELECT") {
            self.pos += 1;
            if !self.at_sym(Sym::RParen) {
                loop {
                    columns.push(self.ident("a column name")?);
                    if self.eat_sym(Sym::Comma).is_none() {
                        break;
                    }
                }
            }
            self.expect_sym(Sym::RParen, "')'")?;
        }
        let source = if self.eat_word("VALUES").is_some() || self.eat_word("VALUE").is_some() {
            let mut rows = Vec::new();
            loop {
                self.expect_sym(Sym::LParen, "'('")?;
                let mut row = Vec::new();
                if !self.at_sym(Sym::RParen) {
                    loop {
                        // CUBRID accepts an unparenthesized subquery as a value.
                        if self.at_word("SELECT") {
                            let s = self.here().start;
                            let query = self.query()?;
                            let span = self.span_from(s);
                            row.push(Expr {
                                kind: ExprKind::Subquery(Box::new(query)),
                                span,
                            });
                        } else {
                            row.push(self.expr()?);
                        }
                        if self.eat_sym(Sym::Comma).is_none() {
                            break;
                        }
                    }
                }
                self.expect_sym(Sym::RParen, "')'")?;
                rows.push(row);
                if self.eat_sym(Sym::Comma).is_none() {
                    break;
                }
            }
            InsertSource::Values(rows)
        } else if self.at_word("DEFAULT") && self.word_at(1, "VALUES") {
            self.pos += 2;
            InsertSource::DefaultValues
        } else if self.eat_word("SET").is_some() {
            InsertSource::Set(self.assignments()?)
        } else if self.at_word("SELECT") || self.at_sym(Sym::LParen) {
            InsertSource::Query(Box::new(self.query()?))
        } else if self.at_word("WITH") {
            let s = self.here().start;
            self.pos = self.toks.len();
            let span = self.span_from(s);
            self.unsupported(span, "a WITH clause");
            InsertSource::Unsupported
        } else {
            return Err(self.expected("VALUES, SET, DEFAULT VALUES or a query"));
        };
        let mut on_duplicate_update = Vec::new();
        if self.at_word("ON") && self.word_at(1, "DUPLICATE") {
            self.pos += 2;
            self.expect_word("KEY")?;
            self.expect_word("UPDATE")?;
            on_duplicate_update = self.assignments()?;
        }
        Ok(Insert {
            table,
            columns,
            source,
            on_duplicate_update,
            span: self.span_from(start),
        })
    }

    // --- Expressions ---------------------------------------------------------

    fn expr(&mut self) -> PResult<Expr> {
        self.nested(|p| p.expr_bp(prec::OR))
    }

    fn binary(left: Expr, op: BinaryOp, right: Expr) -> Expr {
        let span = left.span.to(right.span);
        Expr {
            kind: ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            span,
        }
    }

    fn comparison_op(&self) -> Option<BinaryOp> {
        match self.peek()?.kind {
            TokenKind::Sym(Sym::Eq) => Some(BinaryOp::Eq),
            TokenKind::Sym(Sym::NullSafeEq) => Some(BinaryOp::NullSafeEq),
            TokenKind::Sym(Sym::NotEq) => Some(BinaryOp::NotEq),
            TokenKind::Sym(Sym::Lt) => Some(BinaryOp::Lt),
            TokenKind::Sym(Sym::Le) => Some(BinaryOp::Le),
            TokenKind::Sym(Sym::Gt) => Some(BinaryOp::Gt),
            TokenKind::Sym(Sym::Ge) => Some(BinaryOp::Ge),
            TokenKind::Word if self.at_any_word(CONTAINMENT_OPS) => Some(BinaryOp::Containment),
            _ => None,
        }
    }

    /// A left-associative binary operator at the current token, with its
    /// precedence. Comparison and predicate operators are handled separately.
    fn infix_op(&self) -> Option<(BinaryOp, u8)> {
        let t = self.peek()?;
        let op = match t.kind {
            TokenKind::Sym(Sym::Pipe) => (BinaryOp::BitOr, prec::BIT_OR),
            TokenKind::Sym(Sym::Amp) => (BinaryOp::BitAnd, prec::BIT_AND),
            TokenKind::Sym(Sym::Shl) => (BinaryOp::Shl, prec::SHIFT),
            TokenKind::Sym(Sym::Shr) => (BinaryOp::Shr, prec::SHIFT),
            TokenKind::Sym(Sym::Plus) => (BinaryOp::Add, prec::ADD),
            TokenKind::Sym(Sym::Minus) => (BinaryOp::Sub, prec::ADD),
            TokenKind::Sym(Sym::Concat) => (BinaryOp::Concat, prec::ADD),
            TokenKind::Sym(Sym::Star) => (BinaryOp::Mul, prec::MUL),
            TokenKind::Sym(Sym::Slash) => (BinaryOp::Div, prec::MUL),
            TokenKind::Sym(Sym::Percent) => (BinaryOp::Mod, prec::MUL),
            TokenKind::Sym(Sym::Caret) => (BinaryOp::BitXor, prec::BIT_XOR),
            TokenKind::Word if t.is_word(self.src, "OR") => (BinaryOp::Or, prec::OR),
            TokenKind::Word if t.is_word(self.src, "XOR") => (BinaryOp::Xor, prec::XOR),
            TokenKind::Word if t.is_word(self.src, "AND") => (BinaryOp::And, prec::AND),
            TokenKind::Word if t.is_word(self.src, "DIV") => (BinaryOp::IntDiv, prec::MUL),
            TokenKind::Word if t.is_word(self.src, "MOD") => (BinaryOp::Mod, prec::MUL),
            _ => return None,
        };
        Some(op)
    }

    fn at_predicate(&self) -> bool {
        self.comparison_op().is_some()
            || self.at_any_word(&["IS", "IN", "BETWEEN", "LIKE", "REGEXP", "RLIKE"])
            || (self.at_word("NOT")
                && ["IN", "BETWEEN", "LIKE", "REGEXP", "RLIKE"]
                    .iter()
                    .any(|k| self.word_at(1, k)))
    }

    /// Precedence climbing over binary operators with at least `min` binding.
    fn expr_bp(&mut self, min: u8) -> PResult<Expr> {
        let mut left = if min <= prec::NOT && self.at_word("NOT") {
            let kw = self.here();
            self.pos += 1;
            let operand = self.nested(|p| p.expr_bp(prec::NOT))?;
            let span = kw.to(operand.span);
            Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                },
                span,
            }
        } else {
            self.unary_expr()?
        };
        loop {
            if self.at_predicate() {
                if prec::PREDICATE < min {
                    return Ok(left);
                }
                left = self.predicate(left)?;
                continue;
            }
            let Some((op, p)) = self.infix_op() else {
                return Ok(left);
            };
            if p < min {
                return Ok(left);
            }
            self.pos += 1;
            let right = self.expr_bp(p + 1)?;
            left = Self::binary(left, op, right);
        }
    }

    /// True if the current token opens a parenthesized query. `((SELECT ...)`
    /// can also start an expression or a list, so the token after the inner
    /// group decides. `allow_double` says if `((SELECT ...))` is a query.
    fn at_paren_query(&self, allow_double: bool) -> bool {
        if !self.at_sym(Sym::LParen) {
            return false;
        }
        if self.word_at(1, "SELECT") {
            return true;
        }
        if !(self.sym_at(1, Sym::LParen) && self.word_at(2, "SELECT")) {
            return false;
        }
        self.balanced_end(self.pos + 1, Sym::LParen, Sym::RParen)
            .and_then(|end| self.toks.get(end))
            .is_none_or(|t| {
                (allow_double && t.kind == TokenKind::Sym(Sym::RParen))
                    || AFTER_SET_OPERAND.iter().any(|k| t.is_word(self.src, k))
            })
    }

    fn paren_query(&mut self) -> PResult<Query> {
        self.expect_sym(Sym::LParen, "'('")?;
        let q = self.query()?;
        self.expect_sym(Sym::RParen, "')'")?;
        Ok(q)
    }

    /// One comparison or predicate applied to `left`.
    fn predicate(&mut self, left: Expr) -> PResult<Expr> {
        let start = left.span.start;
        let operand = |p: &mut Self| p.expr_bp(prec::PREDICATE + 1);
        if let Some(op) = self.comparison_op() {
            self.pos += 1;
            if self.at_any_word(&["ANY", "SOME", "ALL"]) && self.sym_at(1, Sym::LBrace) {
                self.pos += 1;
                let right = self.unary_expr()?;
                return Ok(Self::binary(left, op, right));
            }
            if self.at_any_word(&["ANY", "SOME", "ALL"]) && self.sym_at(1, Sym::LParen) {
                self.pos += 1;
                let query = self.paren_query()?;
                return Ok(Expr {
                    kind: ExprKind::Quantified {
                        expr: Box::new(left),
                        op,
                        query: Box::new(query),
                    },
                    span: self.span_from(start),
                });
            }
            let right = operand(self)?;
            return Ok(Self::binary(left, op, right));
        }
        if self.eat_word("IS").is_some() {
            let negated = self.eat_word("NOT").is_some();
            if self.eat_word("NULL").is_none()
                && self.eat_word("TRUE").is_none()
                && self.eat_word("FALSE").is_none()
                && self.eat_word("UNKNOWN").is_none()
            {
                return Err(self.expected("NULL, TRUE, FALSE or UNKNOWN"));
            }
            return Ok(Expr {
                kind: ExprKind::IsNull {
                    expr: Box::new(left),
                    negated,
                },
                span: self.span_from(start),
            });
        }
        let negated = self.eat_word("NOT").is_some();
        let kind = if self.eat_word("IN").is_some() {
            if self.at_sym(Sym::LBrace) {
                let right = self.unary_expr()?;
                let set = Self::binary(left, BinaryOp::Containment, right);
                return Ok(if negated {
                    Expr {
                        span: self.span_from(start),
                        kind: ExprKind::Unary {
                            op: UnaryOp::Not,
                            operand: Box::new(set),
                        },
                    }
                } else {
                    set
                });
            }
            // `IN ((SELECT ...))` is a list with one scalar subquery.
            if self.at_paren_query(false) {
                let query = self.paren_query()?;
                ExprKind::InSubquery {
                    expr: Box::new(left),
                    negated,
                    query: Box::new(query),
                }
            } else {
                self.expect_sym(Sym::LParen, "'(' after IN")?;
                let mut list = vec![self.expr()?];
                while self.eat_sym(Sym::Comma).is_some() {
                    list.push(self.expr()?);
                }
                self.expect_sym(Sym::RParen, "')'")?;
                ExprKind::InList {
                    expr: Box::new(left),
                    negated,
                    list,
                }
            }
        } else if self.eat_word("BETWEEN").is_some() {
            let low = operand(self)?;
            self.expect_word("AND")?;
            let high = operand(self)?;
            ExprKind::Between {
                expr: Box::new(left),
                negated,
                low: Box::new(low),
                high: Box::new(high),
            }
        } else if self.eat_word("LIKE").is_some() {
            let pattern = operand(self)?;
            let escape = if self.eat_word("ESCAPE").is_some() {
                Some(Box::new(operand(self)?))
            } else {
                None
            };
            ExprKind::Like {
                expr: Box::new(left),
                negated,
                pattern: Box::new(pattern),
                escape,
            }
        } else if self.eat_word("REGEXP").is_some() || self.eat_word("RLIKE").is_some() {
            self.eat_word("BINARY");
            let right = operand(self)?;
            let matched = Self::binary(left, BinaryOp::Regexp, right);
            if !negated {
                return Ok(matched);
            }
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand: Box::new(matched),
            }
        } else {
            return Err(self.expected("IN, BETWEEN, LIKE or REGEXP after NOT"));
        };
        Ok(Expr {
            kind,
            span: self.span_from(start),
        })
    }

    fn unary_expr(&mut self) -> PResult<Expr> {
        let op = match self.peek().map(|t| &t.kind) {
            Some(TokenKind::Sym(Sym::Minus)) => Some(UnaryOp::Neg),
            Some(TokenKind::Sym(Sym::Plus)) => Some(UnaryOp::Plus),
            Some(TokenKind::Sym(Sym::Tilde)) => Some(UnaryOp::BitNot),
            Some(TokenKind::Sym(Sym::Bang)) => Some(UnaryOp::Not),
            _ if self.at_word("PRIOR") => Some(UnaryOp::Prior),
            _ if self.at_word("CONNECT_BY_ROOT") => Some(UnaryOp::ConnectByRoot),
            _ => None,
        };
        if let Some(op) = op {
            let start = self.here().start;
            self.pos += 1;
            let operand = self.nested(|p| p.unary_expr())?;
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op,
                    operand: Box::new(operand),
                },
                span: self.span_from(start),
            });
        }
        let mut e = self.primary()?;
        loop {
            if self.eat_word("COLLATE").is_some() {
                let name = self.object_name("a collation name")?;
                let right = Expr {
                    span: name.span,
                    kind: ExprKind::Name(name),
                };
                e = Self::binary(e, BinaryOp::Collate, right);
            } else if self.eat_sym(Sym::Arrow).is_some() || self.eat_sym(Sym::LongArrow).is_some() {
                let right = self.primary()?;
                e = Self::binary(e, BinaryOp::JsonExtract, right);
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> PResult<Expr> {
        let Some(tok) = self.peek() else {
            return Err(self.expected("an expression"));
        };
        let start = tok.span.start;
        let simple = |p: &mut Self, kind| {
            p.pos += 1;
            Ok(Expr {
                kind,
                span: tok.span,
            })
        };
        match &tok.kind {
            TokenKind::Number | TokenKind::String => return simple(self, ExprKind::Literal),
            TokenKind::Param => return simple(self, ExprKind::Param),
            TokenKind::Sym(Sym::LParen) => {
                if self.at_paren_query(true) {
                    let query = self.paren_query()?;
                    return Ok(Expr {
                        kind: ExprKind::Subquery(Box::new(query)),
                        span: self.span_from(start),
                    });
                }
                self.pos += 1;
                let mut list = vec![self.expr()?];
                while self.eat_sym(Sym::Comma).is_some() {
                    list.push(self.expr()?);
                }
                self.expect_sym(Sym::RParen, "')'")?;
                let span = self.span_from(start);
                return Ok(if list.len() == 1 {
                    let inner = list.pop().expect("one element");
                    Expr {
                        kind: inner.kind,
                        span,
                    }
                } else {
                    Expr {
                        kind: ExprKind::Tuple(list),
                        span,
                    }
                });
            }
            TokenKind::Sym(Sym::LBrace) => {
                self.skip_balanced(Sym::LBrace, Sym::RBrace, "collection literal")?;
                let span = self.span_from(start);
                self.unsupported(span, "a collection literal");
                return Ok(Expr {
                    kind: ExprKind::Unsupported,
                    span,
                });
            }
            TokenKind::QuotedIdent => return self.name_or_call(),
            TokenKind::Word => {}
            _ => return Err(self.expected("an expression")),
        }
        // Words.
        if tok.is_word(self.src, "NULL") {
            return simple(self, ExprKind::Null);
        }
        if ["TRUE", "FALSE", "UNKNOWN"]
            .iter()
            .any(|k| tok.is_word(self.src, k))
        {
            return simple(self, ExprKind::Literal);
        }
        if tok.is_word(self.src, "DEFAULT") && !self.sym_at(1, Sym::LParen) {
            return simple(self, ExprKind::Default);
        }
        if TYPED_LITERALS.iter().any(|k| tok.is_word(self.src, k))
            && self
                .peek_nth(1)
                .is_some_and(|t| t.kind == TokenKind::String)
        {
            self.pos += 2;
            return Ok(Expr {
                kind: ExprKind::Literal,
                span: self.span_from(start),
            });
        }
        if tok.is_word(self.src, "CASE") {
            return self.case_expr();
        }
        if tok.is_word(self.src, "EXISTS") {
            self.pos += 1;
            let query = self.paren_query()?;
            return Ok(Expr {
                kind: ExprKind::Exists {
                    negated: false,
                    query: Box::new(query),
                },
                span: self.span_from(start),
            });
        }
        if tok.is_word(self.src, "CAST") && self.sym_at(1, Sym::LParen) {
            self.pos += 2;
            let expr = self.expr()?;
            self.expect_word("AS")?;
            // The target type: words with an optional parenthesized size.
            if !matches!(self.peek().map(|t| &t.kind), Some(TokenKind::Word)) {
                return Err(self.expected("a data type"));
            }
            while self.peek().is_some_and(|t| t.kind == TokenKind::Word) {
                self.pos += 1;
            }
            if self.at_sym(Sym::LParen) {
                self.skip_balanced(Sym::LParen, Sym::RParen, "type size")?;
            }
            self.expect_sym(Sym::RParen, "')'")?;
            return Ok(Expr {
                kind: ExprKind::Cast {
                    expr: Box::new(expr),
                },
                span: self.span_from(start),
            });
        }
        if tok.is_word(self.src, "INTERVAL") {
            self.pos += 1;
            let value = self.expr_bp(prec::PREDICATE + 1)?;
            match self.peek() {
                Some(t) if t.kind == TokenKind::Word && !self.is_reserved(t) => self.pos += 1,
                _ => return Err(self.expected("an interval unit")),
            }
            return Ok(Expr {
                kind: ExprKind::Interval {
                    value: Box::new(value),
                },
                span: self.span_from(start),
            });
        }
        if self.is_reserved(tok) {
            if self.sym_at(1, Sym::LParen)
                && FUNCTION_KEYWORDS.iter().any(|k| tok.is_word(self.src, k))
            {
                self.pos += 1;
                let ident = Ident {
                    value: tok.span.text(self.src).to_string(),
                    quoted: false,
                    span: tok.span,
                };
                return self.call(ObjectName {
                    parts: vec![ident],
                    span: tok.span,
                });
            }
            return Err(self.expected("an expression"));
        }
        self.name_or_call()
    }

    fn case_expr(&mut self) -> PResult<Expr> {
        let start = self.expect_word("CASE")?.start;
        let operand = if self.at_word("WHEN") {
            None
        } else {
            Some(Box::new(self.expr()?))
        };
        let mut branches = Vec::new();
        while self.eat_word("WHEN").is_some() {
            let cond = self.expr()?;
            self.expect_word("THEN")?;
            branches.push((cond, self.expr()?));
        }
        if branches.is_empty() {
            return Err(self.expected("WHEN"));
        }
        let otherwise = if self.eat_word("ELSE").is_some() {
            Some(Box::new(self.expr()?))
        } else {
            None
        };
        self.expect_word("END")?;
        Ok(Expr {
            kind: ExprKind::Case {
                operand,
                branches,
                otherwise,
            },
            span: self.span_from(start),
        })
    }

    fn name_or_call(&mut self) -> PResult<Expr> {
        let name = self.object_name("an expression")?;
        if self.at_sym(Sym::LParen) && self.sym_at(1, Sym::Plus) && self.sym_at(2, Sym::RParen) {
            let s = self.here().start;
            self.pos += 3;
            let span = self.span_from(s);
            self.unsupported(span, "the (+) outer join marker");
            return Ok(Expr {
                span: name.span,
                kind: ExprKind::Name(name),
            });
        }
        if !self.at_sym(Sym::LParen) {
            return Ok(Expr {
                span: name.span,
                kind: ExprKind::Name(name),
            });
        }
        self.call(name)
    }

    /// A function call; the current token is the opening parenthesis.
    fn call(&mut self, name: ObjectName) -> PResult<Expr> {
        let start = name.span.start;
        let open = self.pos;
        let mark = self.unsupported.len();
        let args = match self.call_args() {
            Ok(args) => args,
            Err(err) => {
                // Arguments with keyword syntax are outside the subset; any
                // other failure is a real syntax error.
                self.unsupported.truncate(mark);
                self.pos = open;
                let Some(close) = self.balanced_end(open, Sym::LParen, Sym::RParen) else {
                    return Err(err);
                };
                if err.category != Category::Syntax || !self.has_special_args(&name, open, close) {
                    return Err(err);
                }
                self.skip_balanced(Sym::LParen, Sym::RParen, "argument list")?;
                let span = self.span_from(start);
                let what = format!(
                    "the argument syntax of {}",
                    name.span.text(self.src).to_ascii_uppercase()
                );
                self.unsupported(span, &what);
                return Ok(Expr {
                    kind: ExprKind::Unsupported,
                    span,
                });
            }
        };
        // Analytic and ordered-set modifiers after the argument list.
        let s = self.here().start;
        let mut modified = false;
        loop {
            if (self.at_word("IGNORE") || self.at_word("RESPECT")) && self.word_at(1, "NULLS") {
                self.pos += 2;
            } else if (self.at_word("WITHIN") && self.word_at(1, "GROUP")) || self.at_word("KEEP") {
                self.pos += if self.at_word("KEEP") { 1 } else { 2 };
                if !self.at_sym(Sym::LParen) {
                    return Err(self.expected("'('"));
                }
                self.skip_balanced(Sym::LParen, Sym::RParen, "ordered-set clause")?;
            } else if self.eat_word("OVER").is_some() {
                if self.at_sym(Sym::LParen) {
                    self.skip_balanced(Sym::LParen, Sym::RParen, "OVER clause")?;
                } else {
                    self.ident("a window name")?;
                }
            } else {
                break;
            }
            modified = true;
        }
        if modified {
            let span = self.span_from(s);
            self.unsupported(span, "an analytic or ordered-set function clause");
            return Ok(Expr {
                kind: ExprKind::Unsupported,
                span: self.span_from(start),
            });
        }
        Ok(Expr {
            kind: ExprKind::Function { name, args },
            span: self.span_from(start),
        })
    }

    /// True if a keyword from [`SPECIAL_ARG_WORDS`] appears directly inside
    /// the parentheses spanning token indexes `open..close`, or `IN` for
    /// `POSITION`.
    fn has_special_args(&self, name: &ObjectName, open: usize, close: usize) -> bool {
        let position = name.span.text(self.src).eq_ignore_ascii_case("POSITION");
        let mut depth = 0usize;
        for t in &self.toks[open..close] {
            match t.kind {
                TokenKind::Sym(Sym::LParen) => depth += 1,
                TokenKind::Sym(Sym::RParen) => depth = depth.saturating_sub(1),
                TokenKind::Word
                    if depth == 1
                        && (SPECIAL_ARG_WORDS.iter().any(|k| t.is_word(self.src, k))
                            || (position && t.is_word(self.src, "IN"))) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn call_args(&mut self) -> PResult<FunctionArgs> {
        self.expect_sym(Sym::LParen, "'('")?;
        if self.at_sym(Sym::Star) && self.sym_at(1, Sym::RParen) {
            let span = self.here();
            self.pos += 2;
            return Ok(FunctionArgs::Star(span));
        }
        let distinct = if self.eat_word("DISTINCT").is_some() || self.eat_word("UNIQUE").is_some() {
            true
        } else {
            self.eat_word("ALL");
            false
        };
        let mut args = Vec::new();
        if !self.at_sym(Sym::RParen) {
            loop {
                // Collection constructors such as SET(SELECT ...) take a bare query.
                if self.at_word("SELECT") {
                    let s = self.here().start;
                    let query = self.query()?;
                    let span = self.span_from(s);
                    args.push(Expr {
                        kind: ExprKind::Subquery(Box::new(query)),
                        span,
                    });
                    if self.eat_sym(Sym::Comma).is_none() {
                        break;
                    }
                    continue;
                }
                args.push(self.expr()?);
                if self.eat_sym(Sym::Comma).is_none() {
                    break;
                }
            }
        }
        self.expect_sym(Sym::RParen, "')'")?;
        Ok(FunctionArgs::List { distinct, args })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statuses(src: &str) -> Vec<StatementStatus> {
        parse(src).statements.iter().map(|s| s.status).collect()
    }

    fn analyzed(src: &str) {
        let out = parse(src);
        assert!(out.is_fully_analyzed(), "{src}\n{:#?}", out.diagnostics);
    }

    fn error_at(src: &str, text: &str) {
        let out = parse(src);
        let d = out
            .diagnostics
            .iter()
            .find(|d| d.category == Category::Syntax)
            .unwrap_or_else(|| panic!("no syntax error for {src}: {out:#?}"));
        assert_eq!(d.span.text(src), text, "{src}: {}", d.message);
    }

    fn unsupported_at(src: &str, text: &str) {
        let out = parse(src);
        assert!(!out.has_syntax_errors(), "{src}: {:#?}", out.diagnostics);
        let d = out
            .diagnostics
            .iter()
            .find(|d| d.category == Category::Coverage)
            .unwrap_or_else(|| panic!("no coverage diagnostic for {src}"));
        assert_eq!(d.span.text(src), text);
        assert!(!out.is_fully_analyzed());
    }

    #[test]
    fn statement_boundaries() {
        assert_eq!(
            statuses("SELECT 'a;b' FROM t; SELECT 1;"),
            vec![StatementStatus::Analyzed; 2]
        );
        assert_eq!(statuses(";;SELECT 1;;"), vec![StatementStatus::Analyzed]);
        assert_eq!(
            statuses("SELECT 1 /* ; */ -- ;\n; SELECT 2"),
            vec![StatementStatus::Analyzed; 2]
        );
    }

    #[test]
    fn malformed_statement_does_not_hide_the_next() {
        let out = parse("SELECT FROM t; DELETE FROM u WHERE id = 1;");
        assert_eq!(out.statements[0].status, StatementStatus::SyntaxError);
        assert_eq!(out.statements[1].status, StatementStatus::Analyzed);
    }

    #[test]
    fn expressions() {
        analyzed(
            "SELECT a + b * c - -d, e || 'x', f DIV 2, g MOD 3, h % 4, ~i, j ^ k, l << 1 FROM t",
        );
        analyzed("SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END, CASE b WHEN 1 THEN 2 END FROM t");
        analyzed(
            "SELECT CAST(a AS VARCHAR(10)), CAST(b AS DOUBLE), COUNT(*), COUNT(DISTINCT c) FROM t",
        );
        analyzed("SELECT * FROM t WHERE a IS NOT NULL AND b NOT IN (1, 2) OR c BETWEEN 1 AND 5");
        analyzed("SELECT * FROM t WHERE a LIKE 'x%' ESCAPE '!' AND NOT EXISTS (SELECT 1 FROM u)");
        analyzed(
            "SELECT * FROM t WHERE (a, b) IN (SELECT x, y FROM u) AND c = ANY (SELECT z FROM v)",
        );
        analyzed("SELECT d + INTERVAL '1' DAY, d - INTERVAL '1:30' HOUR_MINUTE FROM t");
        analyzed("SELECT ADDDATE(d, INTERVAL 1 DAY), 'a' COLLATE utf8_bin, ? , :host FROM t");
        analyzed("SELECT t.int, dba.t.col FROM dba.t t WHERE t.c <=> NULL");
    }

    #[test]
    fn queries() {
        analyzed(
            "SELECT DISTINCT a FROM t GROUP BY a WITH ROLLUP HAVING COUNT(*) > 1 ORDER BY a DESC NULLS LAST LIMIT 5, 10",
        );
        analyzed("SELECT a FROM t UNION ALL SELECT b FROM u DIFFERENCE SELECT c FROM v ORDER BY 1");
        analyzed("(SELECT a FROM t) UNION (SELECT b FROM u)");
        analyzed("SELECT * FROM t LEFT OUTER JOIN u ON t.id = u.id CROSS JOIN v NATURAL JOIN w");
        analyzed("SELECT x.* FROM (SELECT a FROM t) x FOR UPDATE");
        analyzed(
            "SELECT LEVEL, CONNECT_BY_ROOT name FROM tree START WITH id = 1 CONNECT BY PRIOR id = mgrid",
        );
    }

    #[test]
    fn parenthesized_subquery_or_query() {
        let selection = |condition: &str| {
            let src = format!("SELECT a FROM t WHERE {condition}");
            analyzed(&src);
            format!("{:?}", parse(&src).statements[0])
        };
        analyzed("SELECT ((SELECT MAX(a) FROM t) + 1) FROM u");
        analyzed("SELECT ((SELECT a FROM t)), ((SELECT a FROM t) UNION (SELECT b FROM u)) FROM v");
        analyzed("SELECT ((SELECT a FROM t) ORDER BY a LIMIT 1) FROM u");
        selection("((SELECT COUNT(*) FROM u) > 0)");
        assert!(selection("((SELECT a FROM t), 1) = (1, 1)").contains("Tuple"));

        for op in ["UNION", "INTERSECT", "DIFFERENCE", "EXCEPT", "MINUS"] {
            for not in ["", "NOT "] {
                let condition = format!("a {not}IN ((SELECT x FROM u) {op} (SELECT y FROM v))");
                assert!(selection(&condition).contains("InSubquery"), "{condition}");
            }
        }
        assert!(selection("a IN (SELECT x FROM u)").contains("InSubquery"));
        assert!(selection("a IN ((SELECT x FROM u))").contains("InList"));
        assert!(selection("a IN ((SELECT x FROM u), 2)").contains("InList"));
        assert!(selection("a IN ((SELECT x FROM u) + 1)").contains("InList"));
        assert!(selection("(a, b) IN ((1, 2), (3, 4))").contains("InList"));
        error_at("SELECT ((SELECT a FROM t) b) FROM u", "b");
    }

    #[test]
    fn dml() {
        analyzed("INSERT INTO t (a, b) VALUES (1, DEFAULT), (2, s.NEXT_VALUE)");
        analyzed("INSERT INTO t SET a = 1 ON DUPLICATE KEY UPDATE a = a + 1");
        analyzed("INSERT INTO t SELECT * FROM u; INSERT INTO t DEFAULT VALUES");
        analyzed("UPDATE t SET a = (SELECT MAX(b) FROM u) WHERE id = 1");
        analyzed("DELETE FROM t a WHERE a.id = 1");
    }

    #[test]
    fn manual_constructs() {
        analyzed(
            "SELECT id FROM tree START WITH mgrid IS NULL CONNECT BY PRIOR id = mgrid ORDER SIBLINGS BY id",
        );
        analyzed("SELECT SUM(n) FROM (SELECT gold FROM p UNION ALL SELECT silver FROM p) AS t(n)");
        analyzed("SELECT a->'$.a', a->>'$.b', json'{\"a\":1}', CAST(1.2F AS DOUBLE) FROM tj");
        analyzed("SELECT MOD(a, 2), LEFT(s, 1), RIGHT(s, 2), a MOD 2, a DIV 2 FROM t");
        analyzed("INSERT INTO t VALUES (8, SELECT name FROM u WHERE name < 'b', DEFAULT)");
        analyzed("SELECT SET(SELECT name FROM people) FROM t");
        analyzed("SELECT * FROM t WHERE a SETEQ b AND c SUBSETEQ d");
    }

    #[test]
    fn manual_constructs_outside_the_subset() {
        unsupported_at("SELECT * FROM h, o WHERE o.y = h.y(+)", "(+)");
        unsupported_at(
            "SELECT * FROM (VALUES (1), (2)) AS t(n)",
            "(VALUES (1), (2))",
        );
        unsupported_at(
            "SELECT * FROM DBLINK(srv, 'SELECT 1') AS t(a INT)",
            "DBLINK(srv, 'SELECT 1')",
        );
        unsupported_at("SELECT * FROM t WHERE a IN {'x', 'y'}", "{'x', 'y'}");
        unsupported_at("SELECT * FROM t WHERE a <= ALL {1, 2}", "{1, 2}");
        unsupported_at(
            "SELECT PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY a) FROM t",
            "WITHIN GROUP (ORDER BY a)",
        );
        unsupported_at(
            "SELECT FIRST_VALUE(a) IGNORE NULLS OVER (ORDER BY a) FROM t",
            "IGNORE NULLS OVER (ORDER BY a)",
        );
        unsupported_at(
            "INSERT INTO t WITH c AS (SELECT 1) SELECT * FROM c",
            "WITH c AS (SELECT 1) SELECT * FROM c",
        );
        unsupported_at("UPDATE STATISTICS ON t1", "UPDATE");
        unsupported_at("SELECT SET(SELECT name FROM people) TO :names", "TO :names");
    }

    #[test]
    fn syntax_errors_are_ranged() {
        error_at("SELECT a FROM t WHERE", "");
        error_at("SELECT a FROM t WHERE;", ";");
        error_at("SELECT a b c FROM t", "c");
        error_at("DELETE FROM a, b WHERE a.id = 1", "b");
        error_at("SELECT COUNT(a FROM t", "FROM");
        error_at("UPDATE t SET a = 1 WHERE b = 2 2", "2");
        error_at("SELECT IF(a IN (1, 2) 1, 0) FROM t", "1");
        error_at("SELECT SUM(CASE WHEN a IN (1, 2) THEN END) FROM t", "END");
        error_at("1 + 1", "1");
        error_at("SELECT d + INTERVAL 1 FROM t", "FROM");
        error_at("SELECT a FROM t WHERE a > INTERVAL 1 AND b = 2", "AND");
    }

    #[test]
    fn unsupported_constructs() {
        unsupported_at(
            "SELECT TRIM(BOTH 'x' FROM a) FROM t",
            "TRIM(BOTH 'x' FROM a)",
        );
        unsupported_at("SELECT EXTRACT(YEAR FROM d) FROM t", "EXTRACT(YEAR FROM d)");
        unsupported_at("SELECT POSITION('a' IN b) FROM t", "POSITION('a' IN b)");
        unsupported_at(
            "SELECT GROUP_CONCAT(a SEPARATOR ',') FROM t",
            "GROUP_CONCAT(a SEPARATOR ',')",
        );
        unsupported_at("SELECT * FROM t LEFT JOIN u USING (id)", "USING (id)");
        unsupported_at(
            "SELECT * FROM ALL parent EXCEPT child",
            "ALL parent EXCEPT child",
        );
        unsupported_at("SELECT a FROM t USING INDEX i1", "USING INDEX i1");
        unsupported_at("REPLACE INTO t VALUES (1)", "REPLACE");
    }

    #[test]
    fn nesting_limit_is_a_coverage_diagnostic() {
        let src = format!("SELECT {}1{} FROM t", "(".repeat(300), ")".repeat(300));
        let out = parse(&src);
        assert!(out.has_incomplete_coverage());
        assert!(!out.has_syntax_errors());
        assert_eq!(
            out.diagnostics[0].code,
            crate::diagnostic::codes::LIMIT_EXCEEDED
        );
        let src = format!(
            "SELECT {}1{} FROM t",
            "(SELECT ".repeat(300),
            ")".repeat(300)
        );
        assert!(parse(&src).has_incomplete_coverage());
        for prefix in ["- ", "NOT ", "~"] {
            let src = format!("SELECT {}1 FROM t", prefix.repeat(300));
            assert!(parse(&src).has_incomplete_coverage(), "{prefix}");
        }
        let src = format!(
            "SELECT {}1{} FROM t",
            "(".repeat(MAX_NESTING - 2),
            ")".repeat(MAX_NESTING - 2)
        );
        assert!(parse(&src).is_fully_analyzed());
    }

    #[test]
    fn input_size_limit() {
        let src = " ".repeat(MAX_INPUT_BYTES + 1);
        let out = parse(&src);
        assert!(out.has_incomplete_coverage());
    }
}
