//! Tokenizer for CUBRID SQL.
//!
//! Comments (`--`, `//` and `/* */`) and whitespace are skipped. Every other
//! byte of the input belongs to exactly one token, so malformed input becomes
//! [`TokenKind::Error`] tokens instead of stopping the scan. That keeps
//! statement boundaries intact after an error.
//!
//! Assumptions (CUBRID server defaults): `ansi_quotes=yes`, so double quotes
//! enclose identifiers, and `no_backslash_escapes=yes`, so a backslash inside
//! a string is an ordinary character.

use crate::diagnostic::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sym {
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Dot,
    Semicolon,
    Star,
    Plus,
    Minus,
    Slash,
    Percent,
    Eq,
    NullSafeEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Concat,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Bang,
    Shl,
    Shr,
    At,
    /// `->`, JSON path extraction.
    Arrow,
    /// `->>`, JSON path extraction returning text.
    LongArrow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// A bare word: an identifier or a keyword.
    Word,
    /// An identifier enclosed in double quotes, square brackets or backticks.
    QuotedIdent,
    /// A character or bit string, with any prefix (`N`, `X`, `B`, `_charset`).
    String,
    Number,
    /// A host variable: `?` or `:name`.
    Param,
    Sym(Sym),
    /// Malformed input; the message says why.
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    /// True for a bare word equal to `kw`, ignoring ASCII case.
    pub fn is_word(&self, source: &str, kw: &str) -> bool {
        self.kind == TokenKind::Word && self.span.text(source).eq_ignore_ascii_case(kw)
    }
}

const BOM: char = '\u{feff}';

pub fn tokenize(source: &str) -> Vec<Token> {
    Lexer {
        src: source,
        pos: 0,
        tokens: Vec::new(),
    }
    .run()
}

struct Lexer<'s> {
    src: &'s str,
    pos: usize,
    tokens: Vec<Token>,
}

fn is_word_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_word_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '#' || c == '$'
}

impl<'s> Lexer<'s> {
    fn rest(&self) -> &'s str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.pos),
        });
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn run(mut self) -> Vec<Token> {
        if self.src.starts_with(BOM) {
            self.pos = BOM.len_utf8();
        }
        while let Some(c) = self.peek() {
            let start = self.pos;
            match c {
                c if c.is_whitespace() => {
                    self.bump();
                }
                '-' if self.peek_at(1) == Some('-') => self.line_comment(),
                '/' if self.peek_at(1) == Some('/') => self.line_comment(),
                '/' if self.peek_at(1) == Some('*') => self.block_comment(),
                '\'' => self.string(start),
                '"' => self.quoted_ident(start, '"'),
                '`' => self.quoted_ident(start, '`'),
                '[' => self.quoted_ident(start, ']'),
                '0' if matches!(self.peek_at(1), Some('x' | 'X' | 'b' | 'B'))
                    && self.peek_at(2).is_some_and(|c| c.is_ascii_alphanumeric()) =>
                {
                    self.prefixed_number(start)
                }
                c if c.is_ascii_digit() => self.number(start),
                '.' if self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) => self.number(start),
                c if is_word_start(c) => self.word(start),
                '?' => {
                    self.bump();
                    self.push(TokenKind::Param, start);
                }
                ':' if self.peek_at(1).is_some_and(is_word_start) => {
                    self.bump();
                    while self.peek().is_some_and(is_word_continue) {
                        self.bump();
                    }
                    self.push(TokenKind::Param, start);
                }
                _ => self.symbol(start, c),
            }
        }
        self.tokens
    }

    fn line_comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.bump();
        }
    }

    fn block_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        match self.rest().find("*/") {
            Some(i) => self.pos += i + 2,
            None => {
                self.pos = self.src.len();
                self.push(TokenKind::Error("unterminated block comment".into()), start);
            }
        }
    }

    /// Scans a single-quoted body starting at the opening quote. A doubled
    /// quote is an escaped quote. Returns false if the input ends first.
    fn quoted_body(&mut self) -> bool {
        self.bump(); // opening quote
        loop {
            match self.bump() {
                None => return false,
                Some('\'') => {
                    if self.peek() == Some('\'') {
                        self.bump();
                    } else {
                        return true;
                    }
                }
                Some(_) => {}
            }
        }
    }

    fn string(&mut self, start: usize) {
        if self.quoted_body() {
            self.push(TokenKind::String, start);
        } else {
            self.push(
                TokenKind::Error("unterminated string literal".into()),
                start,
            );
        }
    }

    fn quoted_ident(&mut self, start: usize, close: char) {
        self.bump();
        let body_start = self.pos;
        loop {
            match self.peek() {
                None => {
                    self.push(
                        TokenKind::Error("unterminated quoted identifier".into()),
                        start,
                    );
                    return;
                }
                Some(c) if c == close => {
                    let body = &self.src[body_start..self.pos];
                    self.bump();
                    let kind = if body.is_empty() {
                        TokenKind::Error("empty quoted identifier".into())
                    } else if body.contains(['.', '[', ']']) {
                        TokenKind::Error(
                            "a quoted identifier cannot contain '.', '[' or ']'".into(),
                        )
                    } else {
                        TokenKind::QuotedIdent
                    };
                    self.push(kind, start);
                    return;
                }
                Some(_) => {
                    self.bump();
                }
            }
        }
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
        }
    }

    fn number(&mut self, start: usize) {
        self.digits();
        if self.peek() == Some('.') && self.peek_at(1).is_none_or(|c| !is_word_start(c)) {
            self.bump();
            self.digits();
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let sign = matches!(self.peek_at(1), Some('+' | '-'));
            let digit_at = if sign { 2 } else { 1 };
            if self.peek_at(digit_at).is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
                if sign {
                    self.bump();
                }
                self.digits();
            }
        }
        // A float suffix, as in 1.2F.
        if matches!(self.peek(), Some('f' | 'F'))
            && self.peek_at(1).is_none_or(|c| !is_word_continue(c))
        {
            self.bump();
        }
        self.push(TokenKind::Number, start);
    }

    fn prefixed_number(&mut self, start: usize) {
        self.bump();
        let hex = matches!(self.bump(), Some('x' | 'X'));
        let mut bad = false;
        while let Some(c) = self.peek() {
            if !c.is_ascii_alphanumeric() {
                break;
            }
            bad |= if hex {
                !c.is_ascii_hexdigit()
            } else {
                !matches!(c, '0' | '1')
            };
            self.bump();
        }
        if bad {
            let what = if hex { "hexadecimal" } else { "binary" };
            self.push(TokenKind::Error(format!("invalid {what} literal")), start);
        } else {
            self.push(TokenKind::Number, start);
        }
    }

    fn word(&mut self, start: usize) {
        self.bump();
        while self.peek().is_some_and(is_word_continue) {
            self.bump();
        }
        let word = &self.src[start..self.pos];
        // String prefixes written directly before the quote: N'..', X'..',
        // B'..' and charset introducers such as _utf8'..'.
        let prefix = matches!(word, "N" | "n" | "X" | "x" | "B" | "b")
            || (word.starts_with('_') && word.len() > 1);
        if prefix && self.peek() == Some('\'') {
            self.string(start);
            return;
        }
        self.push(TokenKind::Word, start);
    }

    fn symbol(&mut self, start: usize, c: char) {
        let two = |l: &Self, s: &str| l.rest().starts_with(s);
        let (sym, len) = if two(self, "->>") {
            (Some(Sym::LongArrow), 3)
        } else if two(self, "->") {
            (Some(Sym::Arrow), 2)
        } else if two(self, "<=>") {
            (Some(Sym::NullSafeEq), 3)
        } else if two(self, "<=") {
            (Some(Sym::Le), 2)
        } else if two(self, ">=") {
            (Some(Sym::Ge), 2)
        } else if two(self, "<>") || two(self, "!=") {
            (Some(Sym::NotEq), 2)
        } else if two(self, "||") {
            (Some(Sym::Concat), 2)
        } else if two(self, "<<") {
            (Some(Sym::Shl), 2)
        } else if two(self, ">>") {
            (Some(Sym::Shr), 2)
        } else {
            let sym = match c {
                '(' => Some(Sym::LParen),
                ')' => Some(Sym::RParen),
                '{' => Some(Sym::LBrace),
                '}' => Some(Sym::RBrace),
                ',' => Some(Sym::Comma),
                '.' => Some(Sym::Dot),
                ';' => Some(Sym::Semicolon),
                '*' => Some(Sym::Star),
                '+' => Some(Sym::Plus),
                '-' => Some(Sym::Minus),
                '/' => Some(Sym::Slash),
                '%' => Some(Sym::Percent),
                '=' => Some(Sym::Eq),
                '<' => Some(Sym::Lt),
                '>' => Some(Sym::Gt),
                '&' => Some(Sym::Amp),
                '|' => Some(Sym::Pipe),
                '^' => Some(Sym::Caret),
                '~' => Some(Sym::Tilde),
                '!' => Some(Sym::Bang),
                '@' => Some(Sym::At),
                _ => None,
            };
            (sym, c.len_utf8())
        };
        self.pos += len;
        match sym {
            Some(s) => self.push(TokenKind::Sym(s), start),
            None => self.push(
                TokenKind::Error(format!("unexpected character '{c}'")),
                start,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<(TokenKind, &str)> {
        tokenize(src)
            .into_iter()
            .map(|t| (t.kind.clone(), t.span.text(src)))
            .collect()
    }

    #[test]
    fn comments_are_skipped() {
        let toks = kinds("a -- x; WHERE\n// y; WHERE\n/* z; WHERE */ b");
        assert_eq!(toks, vec![(TokenKind::Word, "a"), (TokenKind::Word, "b")]);
    }

    #[test]
    fn semicolon_in_string_stays_inside() {
        let toks = kinds("'a;''b';");
        assert_eq!(toks[0], (TokenKind::String, "'a;''b'"));
        assert_eq!(toks[1], (TokenKind::Sym(Sym::Semicolon), ";"));
    }

    #[test]
    fn backslash_is_ordinary_in_strings() {
        let toks = kinds(r"'a\' b");
        assert_eq!(toks[0].0, TokenKind::String);
        assert_eq!(toks[0].1, r"'a\'");
    }

    #[test]
    fn quoted_identifiers() {
        let toks = kinds("\"low cost\" [order] `user`");
        assert!(toks.iter().all(|t| t.0 == TokenKind::QuotedIdent));
        assert!(matches!(kinds("[a.b]")[0].0, TokenKind::Error(_)));
        assert!(matches!(kinds("\"a.b\"")[0].0, TokenKind::Error(_)));
    }

    #[test]
    fn string_prefixes_and_numbers() {
        let toks = kinds("N'a' X'a0' B'10' _utf8'x' 0xA0 0b10 1.5e-3 .5 12");
        assert_eq!(toks.len(), 9);
        assert!(toks[..4].iter().all(|t| t.0 == TokenKind::String));
        assert!(toks[4..].iter().all(|t| t.0 == TokenKind::Number));
    }

    #[test]
    fn unterminated_inputs_run_to_end() {
        let src = "SELECT 'abc; x";
        let toks = kinds(src);
        assert_eq!(
            toks[1],
            (
                TokenKind::Error("unterminated string literal".into()),
                "'abc; x"
            )
        );
        let toks = kinds("a /* b");
        assert_eq!(toks[1].1, "/* b");
    }

    #[test]
    fn multibyte_words_and_bom() {
        let src = "\u{feff}SELECT 이름";
        let toks = tokenize(src);
        assert_eq!(toks[0].span, Span::new(3, 9));
        assert_eq!(toks[1].span.text(src), "이름");
    }

    #[test]
    fn operators() {
        let toks = kinds("<=> <= >= <> != || << >> @");
        let syms: Vec<_> = toks
            .iter()
            .map(|t| match t.0 {
                TokenKind::Sym(s) => s,
                _ => panic!(),
            })
            .collect();
        use Sym::*;
        assert_eq!(
            syms,
            vec![NullSafeEq, Le, Ge, NotEq, NotEq, Concat, Shl, Shr, At]
        );
    }

    #[test]
    fn params() {
        let toks = kinds("? :name");
        assert!(toks.iter().all(|t| t.0 == TokenKind::Param));
    }
}
