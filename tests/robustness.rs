//! The parser must never panic, and every range it reports must lie inside
//! the input on character boundaries, whatever the input.

use cubrid_sql_lint::parse;

const SAMPLES: &[&str] = &[
    "SELECT a, b.* FROM t1 a LEFT JOIN t2 b ON a.id = b.id WHERE a.x IN (SELECT y FROM u) ORDER BY 1 LIMIT 2;",
    "UPDATE t SET a = CASE WHEN b > 1 THEN 'x' ELSE \"y\" END WHERE id = ? LIMIT 3;",
    "DELETE a, b FROM a_tbl a INNER JOIN b_tbl b ON a.id = b.id WHERE a.id > 0;",
    "INSERT INTO t (a) VALUES (s.NEXT_VALUE), (DEFAULT) ON DUPLICATE KEY UPDATE a = a + 1;",
    "SELECT id FROM tree START WITH mgrid IS NULL CONNECT BY NOCYCLE PRIOR id = mgrid; -- 끝\r\n// c\n/* x */",
    "SELECT '이름;''x', [order], `user`, N'a', X'0f', 0b1, 1.5e-3, date'2020-01-01' FROM 직원 WHERE x <=> NULL",
    "SELECT ROW_NUMBER() OVER (ORDER BY a), TRIM(BOTH 'x' FROM a), {1,2} FROM t@srv WHERE a SETEQ {1}",
];

fn check(src: &str) {
    let out = parse(src);
    for d in &out.diagnostics {
        assert!(
            d.span.start <= d.span.end && d.span.end <= src.len(),
            "{src:?}: {d:?}"
        );
        assert!(
            src.is_char_boundary(d.span.start) && src.is_char_boundary(d.span.end),
            "{src:?}: {d:?}"
        );
    }
    for s in &out.statements {
        assert!(s.span.end <= src.len());
    }
    if out.is_fully_analyzed() {
        assert!(!out.has_syntax_errors() && !out.has_incomplete_coverage());
    }
}

#[test]
fn every_prefix_and_single_deletion() {
    for sample in SAMPLES {
        let bounds: Vec<usize> = sample
            .char_indices()
            .map(|(i, _)| i)
            .chain([sample.len()])
            .collect();
        for &end in &bounds {
            check(&sample[..end]);
        }
        for w in bounds.windows(2) {
            let mut s = sample[..w[0]].to_string();
            s.push_str(&sample[w[1]..]);
            check(&s);
        }
    }
}

#[test]
fn pseudo_random_token_soup() {
    const PIECES: &[&str] = &[
        "SELECT", "FROM", "WHERE", "UPDATE", "SET", "DELETE", "INSERT", "INTO", "VALUES", "(", ")",
        ",", ";", "'", "\"", "[", "]", "`", "{", "}", "*", ".", "=", "<>", "AND", "OR", "NOT",
        "IN", "BETWEEN", "LIKE", "IS", "NULL", "CASE", "WHEN", "THEN", "END", "a", "t", "1", "'s'",
        "--", "/*", "*/", "//", "\n", "\r\n", "이름", "?", ":v", "@", "OVER", "LIMIT", "ORDER",
        "BY", "JOIN", "ON", "CAST", "AS", "-", "+", "->", "~", "!",
    ];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..3000 {
        let mut src = String::new();
        for _ in 0..(state % 40) {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            src.push_str(PIECES[(state % PIECES.len() as u64) as usize]);
            if state & 1 == 0 {
                src.push(' ');
            }
        }
        check(&src);
        state = state.wrapping_add(1);
    }
}
