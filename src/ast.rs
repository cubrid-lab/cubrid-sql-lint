//! A minimal, spanned syntax tree for the verified SQL subset.
//!
//! The tree keeps only what the rules need. Every node carries the byte range
//! of the text it came from.

use crate::diagnostic::Span;

/// A dotted name such as `t`, `dba.t1` or `order_no.NEXT_VALUE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectName {
    pub parts: Vec<Ident>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    /// The identifier without quotes.
    pub value: String,
    pub quoted: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementKind {
    Query(Box<Query>),
    Insert(Box<Insert>),
    Update(Box<Update>),
    Delete(Box<Delete>),
}

/// A query: one SELECT or several joined by set operators, with optional
/// ORDER BY, LIMIT and FOR UPDATE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub body: SetExpr,
    pub order_by: Vec<OrderItem>,
    pub limit: Option<Limit>,
    pub for_update: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetExpr {
    Select(Box<Select>),
    /// A parenthesized query used as a set operand.
    Query(Box<Query>),
    SetOperation {
        op: SetOperator,
        all: bool,
        left: Box<SetExpr>,
        right: Box<SetExpr>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOperator {
    Union,
    Intersect,
    Difference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Select {
    pub distinct: bool,
    pub items: Vec<SelectItem>,
    pub from: Vec<TableRef>,
    pub selection: Option<Expr>,
    pub start_with: Option<Expr>,
    pub connect_by: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectItem {
    /// `*` or `t.*`.
    Wildcard {
        qualifier: Option<ObjectName>,
        span: Span,
    },
    Expr {
        expr: Expr,
        alias: Option<Ident>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderItem {
    pub expr: Expr,
    pub descending: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub offset: Option<Expr>,
    pub count: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableRef {
    Named {
        name: ObjectName,
        alias: Option<Ident>,
        span: Span,
    },
    Derived {
        query: Box<Query>,
        alias: Option<Ident>,
        span: Span,
    },
    Join {
        left: Box<TableRef>,
        right: Box<TableRef>,
        kind: JoinKind,
        on: Option<Expr>,
        span: Span,
    },
}

impl TableRef {
    pub fn span(&self) -> Span {
        match self {
            TableRef::Named { span, .. }
            | TableRef::Derived { span, .. }
            | TableRef::Join { span, .. } => *span,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Inner,
    Left,
    Right,
    Cross,
    Natural,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insert {
    pub table: ObjectName,
    pub columns: Vec<Ident>,
    pub source: InsertSource,
    pub on_duplicate_update: Vec<Assignment>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertSource {
    Values(Vec<Vec<Expr>>),
    Query(Box<Query>),
    Set(Vec<Assignment>),
    DefaultValues,
    /// A source outside the subset; a coverage diagnostic covers it.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub column: ObjectName,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    /// The UPDATE keyword.
    pub keyword: Span,
    pub tables: Vec<TableRef>,
    pub assignments: Vec<Assignment>,
    pub selection: Option<Expr>,
    pub order_by: Vec<OrderItem>,
    pub limit: Option<Limit>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delete {
    /// The DELETE keyword.
    pub keyword: Span,
    /// Tables rows are removed from (names or aliases).
    pub targets: Vec<TableRef>,
    /// Tables named after FROM (in `DELETE t FROM ...`) or USING; empty for
    /// the single-table form.
    pub from: Vec<TableRef>,
    pub selection: Option<Expr>,
    pub limit: Option<Limit>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Literal,
    Null,
    Default,
    Param,
    /// A column, serial pseudo column or other dotted name.
    Name(ObjectName),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Function {
        name: ObjectName,
        args: FunctionArgs,
    },
    Case {
        operand: Option<Box<Expr>>,
        branches: Vec<(Expr, Expr)>,
        otherwise: Option<Box<Expr>>,
    },
    Cast {
        expr: Box<Expr>,
    },
    Interval {
        value: Box<Expr>,
    },
    IsNull {
        expr: Box<Expr>,
        negated: bool,
    },
    Between {
        expr: Box<Expr>,
        negated: bool,
        low: Box<Expr>,
        high: Box<Expr>,
    },
    Like {
        expr: Box<Expr>,
        negated: bool,
        pattern: Box<Expr>,
        escape: Option<Box<Expr>>,
    },
    InList {
        expr: Box<Expr>,
        negated: bool,
        list: Vec<Expr>,
    },
    InSubquery {
        expr: Box<Expr>,
        negated: bool,
        query: Box<Query>,
    },
    /// `expr op ANY|SOME|ALL (subquery)`.
    Quantified {
        expr: Box<Expr>,
        op: BinaryOp,
        query: Box<Query>,
    },
    Exists {
        negated: bool,
        query: Box<Query>,
    },
    Subquery(Box<Query>),
    Tuple(Vec<Expr>),
    /// A construct outside the subset; a coverage diagnostic covers it.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FunctionArgs {
    /// `f(*)`, as in `COUNT(*)`.
    Star(Span),
    List {
        distinct: bool,
        args: Vec<Expr>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Plus,
    Not,
    BitNot,
    Prior,
    ConnectByRoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    Xor,
    And,
    Eq,
    NullSafeEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    BitOr,
    BitAnd,
    BitXor,
    Shl,
    Shr,
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
    Concat,
    Regexp,
    Collate,
    /// Collection containment: SETEQ, SETNEQ, SUBSET, SUBSETEQ, SUPERSET, SUPERSETEQ.
    Containment,
    /// JSON path extraction: `->` and `->>`.
    JsonExtract,
}

/// Calls `f` on `expr` and every expression inside it, outside nested queries.
pub fn walk_expr<'a>(expr: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(expr);
    match &expr.kind {
        ExprKind::Unary { operand, .. } => walk_expr(operand, f),
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, f);
            walk_expr(right, f);
        }
        ExprKind::Function {
            args: FunctionArgs::List { args, .. },
            ..
        }
        | ExprKind::Tuple(args) => args.iter().for_each(|a| walk_expr(a, f)),
        ExprKind::Case {
            operand,
            branches,
            otherwise,
        } => {
            if let Some(o) = operand {
                walk_expr(o, f);
            }
            for (w, t) in branches {
                walk_expr(w, f);
                walk_expr(t, f);
            }
            if let Some(o) = otherwise {
                walk_expr(o, f);
            }
        }
        ExprKind::Cast { expr }
        | ExprKind::Interval { value: expr }
        | ExprKind::IsNull { expr, .. } => walk_expr(expr, f),
        ExprKind::Between {
            expr, low, high, ..
        } => {
            walk_expr(expr, f);
            walk_expr(low, f);
            walk_expr(high, f);
        }
        ExprKind::Like {
            expr,
            pattern,
            escape,
            ..
        } => {
            walk_expr(expr, f);
            walk_expr(pattern, f);
            if let Some(e) = escape {
                walk_expr(e, f);
            }
        }
        ExprKind::InList { expr, list, .. } => {
            walk_expr(expr, f);
            list.iter().for_each(|a| walk_expr(a, f));
        }
        ExprKind::InSubquery { expr, .. } | ExprKind::Quantified { expr, .. } => walk_expr(expr, f),
        _ => {}
    }
}

/// Where a query appears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryContext {
    /// The query is the operand of `EXISTS`, so its select list is ignored.
    pub in_exists: bool,
}

/// Calls `f` on every query in `stmt`: the statement's own query, derived
/// tables, subqueries in expressions and INSERT sources. Each query is
/// visited once; the selects of its set operations belong to it.
pub fn for_each_query<'a>(stmt: &'a Statement, f: &mut dyn FnMut(&'a Query, QueryContext)) {
    let top = QueryContext { in_exists: false };
    match &stmt.kind {
        StatementKind::Query(q) => visit_query(q, top, f),
        StatementKind::Insert(i) => {
            match &i.source {
                InsertSource::Query(q) => visit_query(q, top, f),
                InsertSource::Values(rows) => rows.iter().flatten().for_each(|e| visit_expr(e, f)),
                InsertSource::Set(a) => a.iter().for_each(|a| visit_expr(&a.value, f)),
                InsertSource::DefaultValues | InsertSource::Unsupported => {}
            }
            i.on_duplicate_update
                .iter()
                .for_each(|a| visit_expr(&a.value, f));
        }
        StatementKind::Update(u) => {
            u.tables.iter().for_each(|t| visit_table(t, f));
            u.assignments.iter().for_each(|a| visit_expr(&a.value, f));
            u.selection.iter().for_each(|e| visit_expr(e, f));
            u.order_by.iter().for_each(|o| visit_expr(&o.expr, f));
            visit_limit(u.limit.as_ref(), f);
        }
        StatementKind::Delete(d) => {
            d.from.iter().for_each(|t| visit_table(t, f));
            d.selection.iter().for_each(|e| visit_expr(e, f));
            visit_limit(d.limit.as_ref(), f);
        }
    }
}

/// The selects that make up `query`'s body, without nested queries.
pub fn query_selects(query: &Query) -> Vec<&Select> {
    fn walk<'a>(body: &'a SetExpr, out: &mut Vec<&'a Select>) {
        match body {
            SetExpr::Select(s) => out.push(s),
            SetExpr::Query(_) => {}
            SetExpr::SetOperation { left, right, .. } => {
                walk(left, out);
                walk(right, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&query.body, &mut out);
    out
}

fn visit_query<'a>(q: &'a Query, ctx: QueryContext, f: &mut dyn FnMut(&'a Query, QueryContext)) {
    f(q, ctx);
    fn body<'a>(b: &'a SetExpr, ctx: QueryContext, f: &mut dyn FnMut(&'a Query, QueryContext)) {
        match b {
            SetExpr::Select(s) => {
                for item in &s.items {
                    if let SelectItem::Expr { expr, .. } = item {
                        visit_expr(expr, f);
                    }
                }
                s.from.iter().for_each(|t| visit_table(t, f));
                for e in [&s.selection, &s.start_with, &s.connect_by, &s.having]
                    .into_iter()
                    .flatten()
                {
                    visit_expr(e, f);
                }
                s.group_by.iter().for_each(|e| visit_expr(e, f));
            }
            SetExpr::Query(q) => visit_query(q, ctx, f),
            SetExpr::SetOperation { left, right, .. } => {
                body(left, ctx, f);
                body(right, ctx, f);
            }
        }
    }
    body(&q.body, ctx, f);
    q.order_by.iter().for_each(|o| visit_expr(&o.expr, f));
    visit_limit(q.limit.as_ref(), f);
}

fn visit_limit<'a>(limit: Option<&'a Limit>, f: &mut dyn FnMut(&'a Query, QueryContext)) {
    if let Some(l) = limit {
        l.offset.iter().for_each(|e| visit_expr(e, f));
        visit_expr(&l.count, f);
    }
}

fn visit_table<'a>(t: &'a TableRef, f: &mut dyn FnMut(&'a Query, QueryContext)) {
    match t {
        TableRef::Named { .. } => {}
        TableRef::Derived { query, .. } => visit_query(query, QueryContext { in_exists: false }, f),
        TableRef::Join {
            left, right, on, ..
        } => {
            visit_table(left, f);
            visit_table(right, f);
            on.iter().for_each(|e| visit_expr(e, f));
        }
    }
}

fn visit_expr<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Query, QueryContext)) {
    walk_expr(e, &mut |e| match &e.kind {
        ExprKind::Exists { query, .. } => visit_query(query, QueryContext { in_exists: true }, f),
        ExprKind::InSubquery { query, .. }
        | ExprKind::Quantified { query, .. }
        | ExprKind::Subquery(query) => visit_query(query, QueryContext { in_exists: false }, f),
        _ => {}
    });
}
