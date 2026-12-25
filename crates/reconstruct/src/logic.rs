//! Stage 10: conditions in code, rebuilt and simplified by the laws of Boolean algebra.
//!
//! - From results to a condition: a truth table → СДНФ, СКНФ, МДНФ, МКНФ, Zhegalkin polynomial by the
//!   Pascal triangle (the textbook hand method) and by the Möbius transform (the fast one).
//! - From a written condition to a shorter one: [`parse`] a Rust-like condition (`!`, `&&`, `||`, parens,
//!   names such as `u.admin`), then [`simplify`] it one law at a time. Every step records the law and the
//!   formula before and after, printable as LaTeX, and the result is checked against the truth table.
//! - [`cognitive`]: the cognitive-complexity cost of a condition (SonarSource rule: +1 for every sequence
//!   of like logical operators), so "shorter" is measured, not guessed.
//! - [`best_form`]: the shortest equivalent condition among the simplified original, factored МДНФ and
//!   factored МКНФ, printed back as Rust.
//!
//! Security: the parser takes at most [`MAX_INPUT`] bytes, [`MAX_DEPTH`] nested levels and
//! [`MAX_VARS`] distinct names, and returns an error instead of panicking or overflowing the stack.

use std::collections::BTreeMap;
use std::fmt;

use crate::boolean::{self as bl, Cube, TruthTable};

pub use crate::boolean::MAX_VARS;

/// Longest condition text the parser accepts.
pub const MAX_INPUT: usize = 64 * 1024;
/// Deepest nesting of parentheses and `!` the parser accepts (recursion depth, stack safety).
pub const MAX_DEPTH: usize = 256;
/// Most rewrite steps [`simplify`] takes; every law below shrinks the formula or moves `¬` inward, so real
/// conditions stop after tens of steps.
pub const MAX_STEPS: usize = 10_000;

// ---------------------------------------------------------------------------------------------------------
// From results to a condition: CNF forms and the Pascal triangle
// ---------------------------------------------------------------------------------------------------------

/// Product of sums (КНФ): AND of clauses. A clause is stored as the cube of the inputs that make it 0,
/// so clause(c) = ⋁_{i fixed in c} (x_i if c.value_i = 0 else ¬x_i) and clause(c)(x) = 0 ⇔ c.covers(x).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pos {
    pub n: usize,
    pub clauses: Vec<Cube>,
}

impl Pos {
    #[inline]
    pub fn eval(&self, x: u32) -> bool {
        !self.clauses.iter().any(|c| c.covers(x))
    }

    pub fn literals(&self) -> u32 {
        self.clauses.iter().map(|c| c.literals(self.n)).sum()
    }

    /// e.g. `(x0 ∨ ¬x1)·(x2)`.
    pub fn show(&self) -> String {
        if self.clauses.is_empty() {
            return "1".into();
        }
        self.clauses
            .iter()
            .map(|c| {
                let lits: Vec<String> = (0..self.n)
                    .filter(|i| c.mask >> i & 1 == 0)
                    .map(|i| {
                        if c.value >> i & 1 == 0 {
                            format!("x{i}")
                        } else {
                            format!("¬x{i}")
                        }
                    })
                    .collect();
                if lits.is_empty() {
                    "0".to_string()
                } else {
                    format!("({})", lits.join(" ∨ "))
                }
            })
            .collect::<Vec<_>>()
            .join("·")
    }
}

fn negate(t: &TruthTable) -> TruthTable {
    let mut r = t.clone();
    for w in r.bits.iter_mut() {
        *w = !*w;
    }
    let rows = t.rows() as usize;
    if rows < 64 {
        r.bits[0] &= (1u64 << rows) - 1;
    }
    r
}

/// Canonical CNF (СКНФ): one full clause per row where f = 0.
pub fn canonical_cnf(t: &TruthTable) -> Pos {
    let zeros = negate(t).ones();
    Pos {
        n: t.n,
        clauses: zeros
            .into_iter()
            .map(|x| Cube { value: x, mask: 0 })
            .collect(),
    }
}

/// Minimal CNF (МКНФ) by duality: minimize ¬f as a sum of products, then De Morgan:
/// f = ¬(¬f) = ¬(⋁ K_j) = ⋀ ¬K_j, and ¬K_j is a clause. The same prime-implicant cover, read on the zeros.
pub fn minimize_cnf(t: &TruthTable) -> Pos {
    let s = bl::minimize(&negate(t));
    Pos {
        n: t.n,
        clauses: s.cubes,
    }
}

/// Largest n for the Pascal-triangle method: it touches 2ⁿ·(2ⁿ+1)/2 cells (n = 12 → 8.4 M).
pub const MAX_TRIANGLE_VARS: usize = 12;

/// Zhegalkin coefficients by the Pascal triangle (метод треугольника): row 0 is f(0), f(1), …, f(2ⁿ−1);
/// each next row is the XOR of neighbours; coefficient a_k is the first cell of row k. Correct because
/// row k, cell 0 = ⊕_j C(k, j)·f(j) mod 2, and by Lucas' theorem C(k, j) is odd ⇔ j ⊆ k (bitwise),
/// which is exactly the Möbius sum. O(4ⁿ): for teaching and for checking; use [`bl::zhegalkin`] in code.
pub fn zhegalkin_triangle(t: &TruthTable) -> TruthTable {
    assert!(
        t.n <= MAX_TRIANGLE_VARS,
        "triangle method is O(4ⁿ): at most {MAX_TRIANGLE_VARS} inputs"
    );
    let mut row: Vec<bool> = (0..t.rows()).map(|x| t.get(x)).collect();
    let mut a = TruthTable::new(t.n);
    for k in 0..t.rows() {
        a.set(k, row[0]);
        for i in 0..row.len() - 1 {
            row[i] ^= row[i + 1];
        }
        row.pop();
    }
    a
}

// ---------------------------------------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------------------------------------

/// A condition: constants, inputs (index into the name list), NOT, and n-ary AND / OR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Const(bool),
    Var(u8),
    Not(Box<Expr>),
    And(Vec<Expr>),
    Or(Vec<Expr>),
}

use Expr::*;

impl Expr {
    /// Value for inputs packed as bits of `x` (input i = bit i).
    pub fn eval(&self, x: u32) -> bool {
        match self {
            Const(b) => *b,
            Var(i) => x >> i & 1 == 1,
            Not(e) => !e.eval(x),
            And(v) => v.iter().all(|e| e.eval(x)),
            Or(v) => v.iter().any(|e| e.eval(x)),
        }
    }

    pub fn table(&self, n: usize) -> TruthTable {
        TruthTable::from_fn(n, |x| self.eval(x))
    }

    /// Number of variable occurrences (literals).
    pub fn literals(&self) -> u32 {
        match self {
            Const(_) => 0,
            Var(_) => 1,
            Not(e) => e.literals(),
            And(v) | Or(v) => v.iter().map(Expr::literals).sum(),
        }
    }

    /// Order-insensitive key: two formulas that differ only in the order of AND/OR operands get the same key.
    fn key(&self) -> String {
        match self {
            Const(b) => (if *b { "1" } else { "0" }).into(),
            Var(i) => format!("v{i}"),
            Not(e) => format!("!{}", e.key()),
            And(v) | Or(v) => {
                let mut ks: Vec<String> = v.iter().map(Expr::key).collect();
                ks.sort();
                format!(
                    "{}({})",
                    if matches!(self, And(_)) { '&' } else { '|' },
                    ks.join(",")
                )
            }
        }
    }

    fn same(&self, o: &Expr) -> bool {
        self == o || self.key() == o.key()
    }

    /// Rust source with the fewest parentheses (`!` binds tighter than `&&`, `&&` tighter than `||`).
    pub fn to_rust(&self, names: &[String]) -> String {
        self.render(names, &RUST, 0)
    }

    /// LaTeX (`\lnot`, `\land`, `\lor`), names in `\mathit{}`.
    pub fn to_latex(&self, names: &[String]) -> String {
        self.render(names, &LATEX, 0)
    }

    /// Plain text with ¬ ∧ ∨.
    pub fn to_text(&self, names: &[String]) -> String {
        self.render(names, &TEXT, 0)
    }

    // prec: 0 top, 1 inside OR, 2 inside AND, 3 under NOT
    fn render(&self, names: &[String], s: &Syntax, prec: u8) -> String {
        let name = |i: u8| (s.name)(names.get(i as usize).map_or("?", |x| x.as_str()));
        match self {
            Const(b) => (if *b { s.t } else { s.f }).into(),
            Var(i) => name(*i),
            Not(e) => format!("{}{}", s.not, e.render(names, s, 3)),
            And(v) => {
                let body = v
                    .iter()
                    .map(|e| e.render(names, s, 2))
                    .collect::<Vec<_>>()
                    .join(s.and);
                if prec > 2 {
                    format!("{}{body}{}", s.lp, s.rp)
                } else {
                    body
                }
            }
            Or(v) => {
                let body = v
                    .iter()
                    .map(|e| e.render(names, s, 1))
                    .collect::<Vec<_>>()
                    .join(s.or);
                if prec > 1 {
                    format!("{}{body}{}", s.lp, s.rp)
                } else {
                    body
                }
            }
        }
    }
}

struct Syntax {
    not: &'static str,
    and: &'static str,
    or: &'static str,
    lp: &'static str,
    rp: &'static str,
    t: &'static str,
    f: &'static str,
    name: fn(&str) -> String,
}

const RUST: Syntax = Syntax {
    not: "!",
    and: " && ",
    or: " || ",
    lp: "(",
    rp: ")",
    t: "true",
    f: "false",
    name: |n| n.to_string(),
};
const TEXT: Syntax = Syntax {
    not: "¬",
    and: " ∧ ",
    or: " ∨ ",
    lp: "(",
    rp: ")",
    t: "1",
    f: "0",
    name: |n| n.to_string(),
};
const LATEX: Syntax = Syntax {
    not: "\\lnot ",
    and: " \\land ",
    or: " \\lor ",
    lp: "\\left(",
    rp: "\\right)",
    t: "1",
    f: "0",
    name: |n| format!("\\mathit{{{}}}", n.replace('_', "\\_")),
};

/// Cognitive complexity of a condition (SonarSource 2017, rule B1): +1 for each sequence of like binary
/// logical operators, read in source order as the condition is printed: `a && b && c` = 1,
/// `a && b || c` = 2, `a && (b || c)` = 2, `!(a || b)` = 1, `a || b && c || d` = 3.
pub fn cognitive(e: &Expr) -> u32 {
    fn ops(e: &Expr, out: &mut Vec<bool>) {
        match e {
            Const(_) | Var(_) => {}
            Not(x) => ops(x, out),
            And(v) | Or(v) => {
                for (i, c) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(matches!(e, And(_)));
                    }
                    ops(c, out);
                }
            }
        }
    }
    let mut seq = Vec::new();
    ops(e, &mut seq);
    seq.iter()
        .enumerate()
        .filter(|&(i, op)| i == 0 || seq[i - 1] != *op)
        .count() as u32
}

// ---------------------------------------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub pos: usize,
    pub msg: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "позиция {}: {}", self.pos, self.msg)
    }
}

impl std::error::Error for ParseError {}

/// A parsed condition and its input names, in order of first appearance (input i = names[i]).
#[derive(Debug, Clone)]
pub struct Condition {
    pub expr: Expr,
    pub names: Vec<String>,
}

/// Parse a Rust-like condition: names (`[A-Za-z_][A-Za-z0-9_.]*`, so `u.admin` is one input), `true`,
/// `false`, `!`, `&&`, `||`, parentheses. Grammar: or = and ('||' and)*; and = un ('&&' un)*;
/// un = '!' un | '(' or ')' | name.
pub fn parse(src: &str) -> Result<Condition, ParseError> {
    if src.len() > MAX_INPUT {
        return Err(ParseError {
            pos: MAX_INPUT,
            msg: "условие слишком длинное",
        });
    }
    let mut p = Parser {
        s: src.as_bytes(),
        i: 0,
        names: Vec::new(),
        index: BTreeMap::new(),
        depth: 0,
    };
    let expr = p.or()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(p.err("лишний текст после условия"));
    }
    Ok(Condition {
        expr,
        names: p.names,
    })
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    names: Vec<String>,
    index: BTreeMap<String, u8>,
    depth: usize,
}

impl Parser<'_> {
    fn err(&self, msg: &'static str) -> ParseError {
        ParseError { pos: self.i, msg }
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, tok: &[u8]) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(tok) {
            self.i += tok.len();
            true
        } else {
            false
        }
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(self.err("слишком глубокая вложенность"))
        } else {
            Ok(())
        }
    }

    fn or(&mut self) -> Result<Expr, ParseError> {
        self.enter()?;
        let mut v = vec![self.and()?];
        while self.eat(b"||") {
            v.push(self.and()?);
        }
        self.depth -= 1;
        Ok(if v.len() == 1 {
            v.pop().unwrap()
        } else {
            Or(v)
        })
    }

    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut v = vec![self.unary()?];
        while self.eat(b"&&") {
            v.push(self.unary()?);
        }
        Ok(if v.len() == 1 {
            v.pop().unwrap()
        } else {
            And(v)
        })
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.ws();
        if self.eat(b"!") {
            self.enter()?;
            let e = self.unary()?;
            self.depth -= 1;
            return Ok(Not(Box::new(e)));
        }
        if self.eat(b"(") {
            let e = self.or()?;
            if !self.eat(b")") {
                return Err(self.err("ожидалась «)»"));
            }
            return Ok(e);
        }
        let start = self.i;
        let ok_first = |c: u8| c.is_ascii_alphabetic() || c == b'_';
        if self.i >= self.s.len() || !ok_first(self.s[self.i]) {
            return Err(self.err("ожидалось имя, «!» или «(»"));
        }
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_alphanumeric() || matches!(self.s[self.i], b'_' | b'.'))
        {
            self.i += 1;
        }
        // only ASCII bytes were consumed, so the slice is valid UTF-8
        let name = std::str::from_utf8(&self.s[start..self.i]).expect("ascii name");
        match name {
            "true" => return Ok(Const(true)),
            "false" => return Ok(Const(false)),
            _ => {}
        }
        if let Some(&k) = self.index.get(name) {
            return Ok(Var(k));
        }
        if self.names.len() >= MAX_VARS {
            return Err(ParseError {
                pos: start,
                msg: "слишком много разных входов (больше 20)",
            });
        }
        let k = self.names.len() as u8;
        self.names.push(name.to_string());
        self.index.insert(name.to_string(), k);
        Ok(Var(k))
    }
}

// ---------------------------------------------------------------------------------------------------------
// Laws and the step-by-step rewrite
// ---------------------------------------------------------------------------------------------------------

/// A law of Boolean algebra used by [`simplify`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Law {
    /// (a ∧ b) ∧ c = a ∧ b ∧ c
    Associativity,
    /// ¬¬a = a
    DoubleNegation,
    /// ¬1 = 0, a ∧ 1 = a, a ∧ 0 = 0, a ∨ 0 = a, a ∨ 1 = 1
    Constants,
    /// ¬(a ∧ b) = ¬a ∨ ¬b, ¬(a ∨ b) = ¬a ∧ ¬b
    DeMorgan,
    /// a ∧ a = a, a ∨ a = a
    Idempotence,
    /// a ∧ ¬a = 0, a ∨ ¬a = 1
    Complement,
    /// a ∨ (a ∧ b) = a, a ∧ (a ∨ b) = a
    Absorption,
    /// a ∨ (¬a ∧ b) = a ∨ b, a ∧ (¬a ∨ b) = a ∧ b (закон Порецкого)
    Poretsky,
    /// (a ∧ b) ∨ (a ∧ c) = a ∧ (b ∨ c), (a ∨ b) ∧ (a ∨ c) = a ∨ (b ∧ c)
    Distributivity,
}

impl Law {
    pub fn name_ru(self) -> &'static str {
        match self {
            Law::Associativity => "ассоциативность (снятие скобок)",
            Law::DoubleNegation => "двойное отрицание",
            Law::Constants => "законы констант",
            Law::DeMorgan => "закон де Моргана",
            Law::Idempotence => "идемпотентность",
            Law::Complement => "закон дополнения",
            Law::Absorption => "закон поглощения",
            Law::Poretsky => "закон Порецкого (склеивание с отрицанием)",
            Law::Distributivity => "дистрибутивность (вынесение общего множителя)",
        }
    }

    /// The law itself in LaTeX.
    pub fn latex(self) -> &'static str {
        match self {
            Law::Associativity => r"(a \land b) \land c = a \land b \land c",
            Law::DoubleNegation => r"\lnot\lnot a = a",
            Law::Constants => r"a \land 1 = a,\; a \land 0 = 0,\; a \lor 0 = a,\; a \lor 1 = 1",
            Law::DeMorgan => {
                r"\lnot(a \land b) = \lnot a \lor \lnot b,\; \lnot(a \lor b) = \lnot a \land \lnot b"
            }
            Law::Idempotence => r"a \land a = a,\; a \lor a = a",
            Law::Complement => r"a \land \lnot a = 0,\; a \lor \lnot a = 1",
            Law::Absorption => r"a \lor (a \land b) = a,\; a \land (a \lor b) = a",
            Law::Poretsky => {
                r"a \lor (\lnot a \land b) = a \lor b,\; a \land (\lnot a \lor b) = a \land b"
            }
            Law::Distributivity => r"(a \land b) \lor (a \land c) = a \land (b \lor c)",
        }
    }
}

/// One rewrite: the law and the whole formula after it.
#[derive(Clone, Debug)]
pub struct Step {
    pub law: Law,
    pub after: Expr,
}

/// The result of [`simplify`]: start, steps, end, and the truth-table check.
#[derive(Clone, Debug)]
pub struct Trace {
    pub start: Expr,
    pub steps: Vec<Step>,
    pub result: Expr,
    /// The result has the same truth table as the start (checked on all 2ⁿ rows).
    pub equivalent: bool,
}

impl Trace {
    /// A LaTeX `aligned` derivation: one line per step with the law named on the right.
    pub fn to_latex(&self, names: &[String]) -> String {
        let mut s = String::from("\\begin{aligned}\n");
        s.push_str(&format!("& {} \\\\\n", self.start.to_latex(names)));
        for st in &self.steps {
            s.push_str(&format!(
                "={}& {} && \\text{{{}}} \\\\\n",
                "",
                st.after.to_latex(names),
                st.law.name_ru()
            ));
        }
        s.push_str("\\end{aligned}");
        s
    }

    /// Laws used, in order of first use, without repeats.
    pub fn laws(&self) -> Vec<Law> {
        let mut v: Vec<Law> = Vec::new();
        for st in &self.steps {
            if !v.contains(&st.law) {
                v.push(st.law);
            }
        }
        v
    }
}

/// Rewrite `e` to a shorter equivalent one law at a time. Strategy: at each step, the first node in
/// pre-order where some law applies, laws tried in the order of [`Law`] (cheap structural laws first,
/// distributivity last). Every law either removes literals or nodes, or moves a negation one level
/// down, so the loop ends; [`MAX_STEPS`] is a guard. `n` is the number of inputs (for the check).
pub fn simplify(e: &Expr, n: usize) -> Trace {
    let mut cur = e.clone();
    let mut steps = Vec::new();
    let mut guard = 0;
    while guard < MAX_STEPS {
        match rewrite(&cur) {
            Some((law, next)) => {
                // merging (a ∧ b) ∧ c prints the same text, so it is applied without a visible step
                if law != Law::Associativity {
                    steps.push(Step {
                        law,
                        after: next.clone(),
                    });
                }
                cur = next;
                guard += 1;
            }
            None => break,
        }
    }
    let equivalent = cur.table(n) == e.table(n);
    Trace {
        start: e.clone(),
        steps,
        result: cur,
        equivalent,
    }
}

/// One rewrite at the first place it applies (pre-order).
fn rewrite(e: &Expr) -> Option<(Law, Expr)> {
    if let Some(r) = rewrite_here(e) {
        return Some(r);
    }
    match e {
        Const(_) | Var(_) => None,
        Not(x) => rewrite(x).map(|(l, y)| (l, Not(Box::new(y)))),
        And(v) | Or(v) => {
            for (i, c) in v.iter().enumerate() {
                if let Some((l, y)) = rewrite(c) {
                    let mut w = v.clone();
                    w[i] = y;
                    return Some((l, if matches!(e, And(_)) { And(w) } else { Or(w) }));
                }
            }
            None
        }
    }
}

fn is_neg_of(a: &Expr, b: &Expr) -> bool {
    matches!(a, Not(x) if x.same(b)) || matches!(b, Not(x) if x.same(a))
}

/// Build AND (`is_and`) or OR of `v`, collapsing 0 and 1 operands.
fn mk(is_and: bool, mut v: Vec<Expr>) -> Expr {
    match v.len() {
        0 => Const(is_and),
        1 => v.pop().unwrap(),
        _ if is_and => And(v),
        _ => Or(v),
    }
}

/// Operands of `e` as seen by a parent of kind `is_and` (a nested node of the other kind is one operand).
fn factors(e: &Expr, is_and: bool) -> Vec<&Expr> {
    match e {
        And(v) if is_and => v.iter().collect(),
        Or(v) if !is_and => v.iter().collect(),
        _ => vec![e],
    }
}

fn rewrite_here(e: &Expr) -> Option<(Law, Expr)> {
    match e {
        Not(x) => match x.as_ref() {
            Not(y) => Some((Law::DoubleNegation, (**y).clone())),
            Const(b) => Some((Law::Constants, Const(!b))),
            And(v) => Some((
                Law::DeMorgan,
                Or(v.iter().map(|c| Not(Box::new(c.clone()))).collect()),
            )),
            Or(v) => Some((
                Law::DeMorgan,
                And(v.iter().map(|c| Not(Box::new(c.clone()))).collect()),
            )),
            Var(_) => None,
        },
        And(v) | Or(v) => nary(matches!(e, And(_)), v),
        _ => None,
    }
}

fn nary(is_and: bool, v: &[Expr]) -> Option<(Law, Expr)> {
    // the "unit" of the operation (1 for AND, 0 for OR) and its "zero" (0 for AND, 1 for OR)
    let unit = is_and;
    // associativity: an operand of the same kind is merged
    if v.iter()
        .any(|c| matches!((c, is_and), (And(_), true) | (Or(_), false)))
    {
        let mut w = Vec::new();
        for c in v {
            match (c, is_and) {
                (And(x), true) | (Or(x), false) => w.extend(x.iter().cloned()),
                _ => w.push(c.clone()),
            }
        }
        return Some((Law::Associativity, mk(is_and, w)));
    }
    // constants
    if v.contains(&Const(!unit)) {
        return Some((Law::Constants, Const(!unit)));
    }
    if v.contains(&Const(unit)) {
        return Some((
            Law::Constants,
            mk(
                is_and,
                v.iter().filter(|c| **c != Const(unit)).cloned().collect(),
            ),
        ));
    }
    // idempotence
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            if v[i].same(&v[j]) {
                let mut w = v.to_vec();
                w.remove(j);
                return Some((Law::Idempotence, mk(is_and, w)));
            }
        }
    }
    // complement
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            if is_neg_of(&v[i], &v[j]) {
                return Some((Law::Complement, Const(!unit)));
            }
        }
    }
    // absorption: a ∨ (a ∧ b) = a — drop operand j if it is of the other kind and contains operand i
    for i in 0..v.len() {
        for j in 0..v.len() {
            if i != j
                && factors(&v[j], !is_and).len() > 1
                && factors(&v[j], !is_and).iter().any(|f| f.same(&v[i]))
            {
                let mut w = v.to_vec();
                w.remove(j);
                return Some((Law::Absorption, mk(is_and, w)));
            }
        }
    }
    // Poretsky: a ∨ (¬a ∧ b) = a ∨ b — remove ¬a from operand j
    for i in 0..v.len() {
        for j in 0..v.len() {
            if i == j {
                continue;
            }
            let fj = factors(&v[j], !is_and);
            if fj.len() > 1 {
                if let Some(k) = fj.iter().position(|f| is_neg_of(f, &v[i])) {
                    let rest: Vec<Expr> = fj
                        .iter()
                        .enumerate()
                        .filter(|&(q, _)| q != k)
                        .map(|(_, f)| (*f).clone())
                        .collect();
                    let mut w = v.to_vec();
                    w[j] = mk(!is_and, rest);
                    return Some((Law::Poretsky, mk(is_and, w)));
                }
            }
        }
    }
    // distributivity: the factor shared by the most operands is taken out of them
    distribute(is_and, v)
}

fn distribute(is_and: bool, v: &[Expr]) -> Option<(Law, Expr)> {
    // inner operands are of the other kind: for OR of ANDs the common factor is an AND-factor
    let inner: Vec<Vec<&Expr>> = v.iter().map(|c| factors(c, !is_and)).collect();
    let mut best: Option<(usize, &Expr)> = None;
    for fs in &inner {
        for f in fs {
            let cnt = inner.iter().filter(|g| g.iter().any(|h| h.same(f))).count();
            if cnt >= 2 && best.is_none_or(|(c, _)| cnt > c) {
                best = Some((cnt, f));
            }
        }
    }
    let (_, f) = best?;
    let f = f.clone();
    let mut with = Vec::new();
    let mut without = Vec::new();
    for (c, fs) in v.iter().zip(&inner) {
        if let Some(k) = fs.iter().position(|h| h.same(&f)) {
            let rest: Vec<Expr> = fs
                .iter()
                .enumerate()
                .filter(|&(q, _)| q != k)
                .map(|(_, h)| (*h).clone())
                .collect();
            with.push(mk(!is_and, rest));
        } else {
            without.push(c.clone());
        }
    }
    // a ∧ (b ∨ c ∨ …), with the rest of the operands kept beside it
    let factored = mk(!is_and, vec![f, mk(is_and, with)]);
    without.push(factored);
    Some((Law::Distributivity, mk(is_and, without)))
}

// ---------------------------------------------------------------------------------------------------------
// Normal forms as expressions and the best form
// ---------------------------------------------------------------------------------------------------------

fn lit(i: usize, positive: bool) -> Expr {
    let v = Var(i as u8);
    if positive {
        v
    } else {
        Not(Box::new(v))
    }
}

/// Sum of products → expression (OR of ANDs).
pub fn sop_expr(s: &bl::Sop) -> Expr {
    let terms = s
        .cubes
        .iter()
        .map(|c| {
            mk(
                true,
                (0..s.n)
                    .filter(|i| c.mask >> i & 1 == 0)
                    .map(|i| lit(i, c.value >> i & 1 == 1))
                    .collect(),
            )
        })
        .collect();
    mk(false, terms)
}

/// Product of sums → expression (AND of ORs).
pub fn pos_expr(p: &Pos) -> Expr {
    let clauses = p
        .clauses
        .iter()
        .map(|c| {
            mk(
                false,
                (0..p.n)
                    .filter(|i| c.mask >> i & 1 == 0)
                    .map(|i| lit(i, c.value >> i & 1 == 0))
                    .collect(),
            )
        })
        .collect();
    mk(true, clauses)
}

/// Largest number of inputs for which [`best_form`] also builds МДНФ/МКНФ (Quine–McCluskey is ~3ⁿ/n).
pub const MAX_MINIMIZE_VARS: usize = 16;

/// A candidate form with its measured size.
#[derive(Clone, Debug)]
pub struct Form {
    pub name: &'static str,
    pub expr: Expr,
    pub literals: u32,
    pub cognitive: u32,
}

impl Form {
    fn new(name: &'static str, expr: Expr) -> Form {
        Form {
            name,
            literals: expr.literals(),
            cognitive: cognitive(&expr),
            expr,
        }
    }
}

/// All candidate forms of a condition, shortest first (by literals, then cognitive complexity):
/// the simplified original, factored МДНФ and factored МКНФ (and the raw МДНФ/МКНФ for reference).
/// Every candidate is checked against the table of the original. Past [`MAX_MINIMIZE_VARS`] inputs only
/// the law-based simplification is returned.
pub fn best_form(c: &Condition) -> Vec<Form> {
    let n = c.names.len();
    if n > MAX_MINIMIZE_VARS {
        return vec![Form::new(
            "исходное, упрощённое законами",
            simplify(&c.expr, n).result,
        )];
    }
    let t = c.expr.table(n);
    let dnf = sop_expr(&bl::minimize(&t));
    let cnf = pos_expr(&minimize_cnf(&t));
    let mut v = vec![
        Form::new("исходное, упрощённое законами", simplify(&c.expr, n).result),
        Form::new("МДНФ после вынесения множителя", simplify(&dnf, n).result),
        Form::new("МКНФ после вынесения множителя", simplify(&cnf, n).result),
        Form::new("МДНФ", dnf),
        Form::new("МКНФ", cnf),
    ];
    for f in &v {
        assert_eq!(f.expr.table(n), t, "{} не равна исходному условию", f.name);
    }
    v.sort_by_key(|f| (f.literals, f.cognitive));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    fn random_table(n: usize, seed: u64) -> TruthTable {
        let mut r = SplitMix64::new(seed);
        TruthTable::from_fn(n, |_| r.next_u64() & 1 == 1)
    }

    #[test]
    fn cnf_forms_equal_the_table() {
        for n in 0..=7 {
            for seed in 0..20 {
                let t = random_table(n, seed * 31 + n as u64);
                let c = canonical_cnf(&t);
                let m = minimize_cnf(&t);
                for x in 0..t.rows() {
                    assert_eq!(c.eval(x), t.get(x));
                    assert_eq!(m.eval(x), t.get(x));
                }
                assert!(m.literals() <= c.literals());
                assert_eq!(pos_expr(&m).table(n), t);
                assert_eq!(sop_expr(&bl::minimize(&t)).table(n), t);
            }
        }
    }

    #[test]
    fn known_cnf() {
        // f = (x0 ∨ x1)·(¬x2): zeros are x0 = x1 = 0 or x2 = 1
        let t = TruthTable::from_fn(3, |x| (x & 3 != 0) && (x & 4 == 0));
        let m = minimize_cnf(&t);
        assert_eq!(m.literals(), 3);
        assert_eq!(canonical_cnf(&t).clauses.len(), 8 - 3);
    }

    #[test]
    fn triangle_equals_moebius() {
        for n in 0..=10 {
            for seed in 0..4 {
                let t = random_table(n, seed + 100 * n as u64);
                assert_eq!(zhegalkin_triangle(&t), bl::zhegalkin(&t), "n = {n}");
            }
        }
    }

    #[test]
    fn triangle_textbook_example() {
        // x0 → x1 = ¬x0 ∨ x1; table by x = x0 + 2·x1: f(0)=1, f(1)=0, f(2)=1, f(3)=1 → 1 ⊕ x0 ⊕ x0x1
        let t = TruthTable::from_fn(2, |x| (x & 1 == 0) || (x & 2 != 0));
        assert_eq!(zhegalkin_triangle(&t).ones(), vec![0, 1, 3]);
    }

    #[test]
    fn parse_and_print() {
        let c =
            parse("!(u.blocked || !u.active) && (u.admin || (u.admin && u.verified) || u.manager)")
                .unwrap();
        assert_eq!(
            c.names,
            [
                "u.blocked",
                "u.active",
                "u.admin",
                "u.verified",
                "u.manager"
            ]
        );
        let again = parse(&c.expr.to_rust(&c.names)).unwrap();
        assert_eq!(again.expr.table(5), c.expr.table(5));
        assert_eq!(cognitive(&c.expr), 5); // || && || && ||
        assert!(parse("a && ").is_err());
        assert!(parse("a b").is_err());
        assert!(parse("(a || b").is_err());
        assert!(parse("ä").is_err());
        assert_eq!(
            parse("true || false").unwrap().expr,
            Or(vec![Const(true), Const(false)])
        );
    }

    #[test]
    fn parser_limits() {
        let deep = format!(
            "{}a{}",
            "(".repeat(MAX_DEPTH + 10),
            ")".repeat(MAX_DEPTH + 10)
        );
        assert_eq!(
            parse(&deep).unwrap_err().msg,
            "слишком глубокая вложенность"
        );
        let nots = format!("{}a", "!".repeat(MAX_DEPTH + 10));
        assert!(parse(&nots).is_err());
        let many = (0..=MAX_VARS)
            .map(|i| format!("v{i}"))
            .collect::<Vec<_>>()
            .join(" || ");
        assert!(parse(&many).is_err());
        assert!(parse(&"a || ".repeat(MAX_INPUT)).is_err());
    }

    #[test]
    fn cognitive_counts_sequences() {
        let cc = |s: &str| cognitive(&parse(s).unwrap().expr);
        assert_eq!(cc("a"), 0);
        assert_eq!(cc("a && b && c"), 1);
        assert_eq!(cc("a && b || c"), 2);
        assert_eq!(cc("a && (b || c)"), 2);
        assert_eq!(cc("a && (b && c)"), 1);
        assert_eq!(cc("!(a || b)"), 1);
        assert_eq!(cc("a || b && c || d"), 3);
    }

    #[test]
    fn user_example_simplifies() {
        let c =
            parse("!(u.blocked || !u.active) && (u.admin || (u.admin && u.verified) || u.manager)")
                .unwrap();
        let tr = simplify(&c.expr, c.names.len());
        assert!(tr.equivalent);
        assert_eq!(
            tr.result.to_rust(&c.names),
            "!u.blocked && u.active && (u.admin || u.manager)"
        );
        let laws = tr.laws();
        assert!(
            laws.contains(&Law::DeMorgan)
                && laws.contains(&Law::DoubleNegation)
                && laws.contains(&Law::Absorption)
        );
        assert!(cognitive(&tr.result) < cognitive(&c.expr));
        assert!(tr.to_latex(&c.names).contains("\\lnot \\mathit{u.blocked}"));
    }

    #[test]
    fn single_laws() {
        let s = |src: &str| {
            let c = parse(src).unwrap();
            let tr = simplify(&c.expr, c.names.len());
            assert!(tr.equivalent, "{src}");
            tr.result.to_rust(&c.names)
        };
        assert_eq!(s("!!a"), "a");
        assert_eq!(s("a && a"), "a");
        assert_eq!(s("a || !a"), "true");
        assert_eq!(s("a && !a && b"), "false");
        assert_eq!(s("a || a && b"), "a");
        assert_eq!(s("a && (a || b)"), "a");
        assert_eq!(s("a || !a && b"), "a || b");
        assert_eq!(s("a && (!a || b)"), "a && b");
        assert_eq!(s("a && b || a && c"), "a && (b || c)");
        assert_eq!(s("(a || b) && (a || c)"), "a || b && c");
        assert_eq!(s("a && true || false"), "a");
        assert_eq!(s("!(a && b)"), "!a || !b");
    }

    #[test]
    fn simplify_random_conditions_stays_equivalent_and_never_grows() {
        let mut r = SplitMix64::new(7);
        fn gen(r: &mut SplitMix64, n: u64, d: u32) -> Expr {
            let k = r.next_u64() % if d == 0 { 2 } else { 5 };
            match k {
                0 | 1 => Var((r.next_u64() % n) as u8),
                2 => Not(Box::new(gen(r, n, d - 1))),
                3 => And((0..2 + r.next_u64() % 2)
                    .map(|_| gen(r, n, d - 1))
                    .collect()),
                _ => Or((0..2 + r.next_u64() % 2)
                    .map(|_| gen(r, n, d - 1))
                    .collect()),
            }
        }
        for _ in 0..2000 {
            let n = 1 + r.next_u64() % 5;
            let e = gen(&mut r, n, 4);
            let tr = simplify(&e, n as usize);
            assert!(tr.equivalent, "{e:?}");
            assert!(tr.steps.len() < 1000);
            assert!(
                tr.result.literals() <= e.literals(),
                "{e:?} → {:?}",
                tr.result
            );
        }
    }

    #[test]
    fn best_form_of_user_example() {
        let c =
            parse("!(u.blocked || !u.active) && (u.admin || (u.admin && u.verified) || u.manager)")
                .unwrap();
        let forms = best_form(&c);
        assert_eq!(forms[0].literals, 4);
        assert_eq!(forms[0].cognitive, 2);
        // the raw МДНФ is longer: ¬b·a·adm ∨ ¬b·a·man = 6 literals
        let dnf = forms.iter().find(|f| f.name == "МДНФ").unwrap();
        assert_eq!(dnf.literals, 6);
    }
}
