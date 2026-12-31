//! Runs the hand-written CODESYS blocks in the tests, beside the built-in program,
//! and compares both in every cycle. It knows the part of Structured Text that
//! those blocks use, and refuses what CODESYS would refuse or warn about:
//! narrowing assignments, unknown names, unsigned numbers below zero.
//!
//! Not known, so not to be used: other function blocks (TON, R_TRIG), TIME,
//! strings, pointers, methods, RETURN.

use super::*;
use std::collections::HashMap;
use std::rc::Rc;

// ---- words ----

#[derive(Clone, PartialEq, Debug)]
enum Tok {
    /// Small letters; ST does not tell them apart.
    Name(String),
    Num(f64, bool),
    Sym(&'static str),
    End,
}

const SYMBOLS: [&str; 24] = [":=", "=>", "<=", ">=", "<>", "**", "..", ":", ";", ",", ".", "(", ")", "[", "]", "+", "-", "*", "/", "<", ">", "=", "&", "#"];

fn words(text: &str) -> Vec<(Tok, usize)> {
    let (mut out, mut line, mut rest) = (Vec::new(), 1, text.trim_start_matches('\u{feff}'));
    while let Some(c) = rest.chars().next() {
        let skip = if rest.starts_with("(*") {
            rest.find("*)").unwrap_or_else(|| panic!("line {line}: comment without end")) + 2
        } else if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if c.is_whitespace() {
            c.len_utf8()
        } else if c.is_ascii_alphabetic() || c == '_' {
            let n = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
            out.push((Tok::Name(rest[..n].to_lowercase()), line));
            n
        } else if c.is_ascii_digit() {
            let mut n = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let mut real = false;
            if rest[n..].starts_with('.') && rest[n + 1..].starts_with(|c: char| c.is_ascii_digit()) {
                real = true;
                n += 1 + rest[n + 1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - n - 1);
            }
            out.push((Tok::Num(rest[..n].parse().unwrap(), real), line));
            n
        } else {
            let s = SYMBOLS.into_iter().find(|s| rest.starts_with(s)).unwrap_or_else(|| panic!("line {line}: {c:?}"));
            out.push((Tok::Sym(s), line));
            s.len()
        };
        line += rest[..skip].matches('\n').count();
        rest = &rest[skip..];
    }
    out.push((Tok::End, line));
    out
}

// ---- types ----

#[derive(Clone, PartialEq, Debug)]
enum Ty {
    Bool,
    /// Bits, and whether it has a sign.
    Int(u32, bool),
    Real,
    LReal,
    /// Numbers as they are written fit anywhere.
    AnyInt,
    AnyReal,
    Struct(Rc<Vec<(String, Ty)>>),
    Array(i64, i64, Rc<Ty>),
}

impl Ty {
    /// Every simple value takes one place in the memory.
    fn size(&self) -> usize {
        match self {
            Ty::Struct(f) => f.iter().map(|f| f.1.size()).sum(),
            Ty::Array(lo, hi, t) => (hi - lo + 1) as usize * t.size(),
            _ => 1,
        }
    }
    fn is_int(&self) -> bool {
        matches!(self, Ty::Int(..) | Ty::AnyInt)
    }
    fn is_number(&self) -> bool {
        self.is_int() || matches!(self, Ty::Real | Ty::LReal | Ty::AnyReal)
    }
    /// Whether CODESYS takes a value of type `v` without a word.
    fn takes(&self, v: &Ty) -> bool {
        match (self, v) {
            (a, b) if a == b => true,
            (Ty::Int(..) | Ty::Real | Ty::LReal, Ty::AnyInt) | (Ty::Real | Ty::LReal, Ty::AnyReal) | (Ty::LReal, Ty::Real) => true,
            (Ty::Real | Ty::LReal, Ty::Int(n, _)) => *n <= if *self == Ty::Real { 16 } else { 32 },
            (Ty::Int(a, sa), Ty::Int(b, sb)) => a > b && (*sa || !sb) || a == b && sa == sb,
            _ => false,
        }
    }
}

fn simple(name: &str) -> Option<Ty> {
    Some(match name {
        "bool" => Ty::Bool,
        "sint" => Ty::Int(8, true),
        "int" => Ty::Int(16, true),
        "dint" => Ty::Int(32, true),
        "usint" | "byte" => Ty::Int(8, false),
        "uint" | "word" => Ty::Int(16, false),
        "udint" | "dword" => Ty::Int(32, false),
        "real" => Ty::Real,
        "lreal" => Ty::LReal,
        _ => return None,
    })
}

// ---- code ----

enum Expr {
    Const(f64),
    Load(Place),
    Un(fn(f64) -> f64, Box<Expr>),
    Bin(fn(f64, f64) -> f64, Box<Expr>, Box<Expr>),
    /// AND and OR work out both sides, as in ST.
    Limit(Box<[Expr; 3]>),
    /// A whole number that must fit its type.
    Fits(Box<Expr>, f64, f64, usize),
}

struct Place {
    base: usize,
    /// Index, bounds, size of an element, line.
    at: Vec<(Expr, i64, i64, usize, usize)>,
}

enum Do {
    Set(Place, Expr),
    Copy(Place, Place, usize),
    If(Vec<(Expr, Vec<Do>)>, Vec<Do>),
    Case(Expr, Vec<(Vec<(f64, f64)>, Vec<Do>)>, Vec<Do>),
    For(usize, Expr, Expr, f64, Vec<Do>),
    While(Expr, Vec<Do>),
    Exit,
    Continue,
}

#[derive(PartialEq)]
enum Flow {
    On,
    Exit,
    Continue,
}

impl Place {
    fn find(&self, m: &[f64]) -> usize {
        self.at.iter().fold(self.base, |base, (e, lo, hi, size, line)| {
            let i = e.eval(m) as i64;
            assert!((*lo..=*hi).contains(&i), "line {line}: index {i} is not within {lo}..{hi}");
            base + (i - lo) as usize * size
        })
    }
}

impl Expr {
    fn eval(&self, m: &[f64]) -> f64 {
        match self {
            Expr::Const(v) => *v,
            Expr::Load(p) => m[p.find(m)],
            Expr::Un(f, a) => f(a.eval(m)),
            Expr::Bin(f, a, b) => f(a.eval(m), b.eval(m)),
            Expr::Limit(e) => e[1].eval(m).max(e[0].eval(m)).min(e[2].eval(m)),
            Expr::Fits(e, lo, hi, line) => {
                let v = e.eval(m);
                assert!(v >= *lo && v <= *hi, "line {line}: {v} does not fit into {lo}..{hi}");
                v
            }
        }
    }
}

fn run(code: &[Do], m: &mut [f64]) -> Flow {
    for d in code {
        let flow = match d {
            Do::Set(p, e) => {
                let v = e.eval(m);
                m[p.find(m)] = v;
                Flow::On
            }
            Do::Copy(to, from, n) => {
                let (to, from) = (to.find(m), from.find(m));
                m.copy_within(from..from + n, to);
                Flow::On
            }
            Do::If(list, other) => match list.iter().find(|c| c.0.eval(m) != 0.0) {
                Some((_, then)) => run(then, m),
                None => run(other, m),
            },
            Do::Case(e, list, other) => {
                let v = e.eval(m);
                match list.iter().find(|c| c.0.iter().any(|(lo, hi)| v >= *lo && v <= *hi)) {
                    Some((_, then)) => run(then, m),
                    None => run(other, m),
                }
            }
            Do::For(var, from, to, by, body) => {
                m[*var] = from.eval(m);
                let to = to.eval(m);
                while if *by > 0.0 { m[*var] <= to } else { m[*var] >= to } {
                    if run(body, m) == Flow::Exit {
                        break;
                    }
                    m[*var] += by;
                }
                Flow::On
            }
            Do::While(e, body) => {
                let mut n = 0;
                while e.eval(m) != 0.0 {
                    n += 1;
                    assert!(n < 100_000, "a WHILE without end");
                    if run(body, m) == Flow::Exit {
                        break;
                    }
                }
                Flow::On
            }
            Do::Exit => Flow::Exit,
            Do::Continue => Flow::Continue,
        };
        if flow != Flow::On {
            return flow;
        }
    }
    Flow::On
}

// ---- parser ----

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
    types: HashMap<String, Ty>,
    /// Place, type, and whether the program may write it.
    vars: HashMap<String, (usize, Ty, bool)>,
    memory: Vec<f64>,
}

type Typed = (Expr, Ty);

impl Parser {
    fn open(&mut self, text: &str) {
        (self.toks, self.i) = (words(text), 0);
    }
    fn line(&self) -> usize {
        self.toks[self.i].1
    }
    fn peek(&self) -> &Tok {
        &self.toks[self.i].0
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.i = (self.i + 1).min(self.toks.len() - 1);
        t
    }
    fn is(&self, w: &str) -> bool {
        match self.peek() {
            Tok::Name(n) => n == w,
            Tok::Sym(s) => *s == w,
            _ => false,
        }
    }
    fn eat(&mut self, w: &str) -> bool {
        let hit = self.is(w);
        if hit {
            self.next();
        }
        hit
    }
    #[track_caller]
    fn need(&mut self, w: &str) {
        assert!(self.eat(w), "line {}: {w} expected, not {:?}", self.line(), self.peek());
    }
    fn name(&mut self) -> String {
        let line = self.line();
        match self.next() {
            Tok::Name(n) => n,
            t => panic!("line {line}: a name expected, not {t:?}"),
        }
    }

    // ---- declarations ----

    fn ty(&mut self) -> Ty {
        if self.eat("array") {
            self.need("[");
            let mut bounds = Vec::new();
            loop {
                let lo = self.constant();
                self.need("..");
                bounds.push((lo as i64, self.constant() as i64));
                if !self.eat(",") {
                    break;
                }
            }
            self.need("]");
            self.need("of");
            let t = self.ty();
            return bounds.into_iter().rev().fold(t, |t, (lo, hi)| Ty::Array(lo, hi, Rc::new(t)));
        }
        let line = self.line();
        let n = self.name();
        simple(&n).or_else(|| self.types.get(&n).cloned()).unwrap_or_else(|| panic!("line {line}: unknown type {n}"))
    }

    fn constant(&mut self) -> f64 {
        let (e, _) = self.expr();
        e.eval(&self.memory)
    }

    /// `a, b : type := value;`
    fn declaration(&mut self) -> (Vec<String>, Ty, Option<f64>) {
        let mut names = vec![self.name()];
        while self.eat(",") {
            names.push(self.name());
        }
        self.need(":");
        let line = self.line();
        let t = self.ty();
        let value = self.eat(":=").then(|| {
            let (e, v) = self.expr();
            assert!(t.takes(&v), "line {line}: {v:?} does not fit into {t:?}");
            e.eval(&self.memory)
        });
        self.need(";");
        (names, t, value)
    }

    fn structure(&mut self, text: &str) {
        self.open(text);
        self.need("type");
        let name = self.name();
        self.need(":");
        self.need("struct");
        let mut fields = Vec::new();
        while !self.eat("end_struct") {
            let (names, t, _) = self.declaration();
            fields.extend(names.into_iter().map(|n| (n, t.clone())));
        }
        self.types.insert(name, Ty::Struct(Rc::new(fields)));
    }

    fn block(&mut self, text: &str) {
        self.open(text);
        self.need("function_block");
        self.name();
        while *self.peek() != Tok::End {
            let part = self.name();
            assert!(["var", "var_input", "var_output"].contains(&part.as_str()), "line {}: {part}", self.line());
            let constant = self.eat("constant");
            while !self.eat("end_var") {
                let line = self.line();
                let (names, t, value) = self.declaration();
                for n in names {
                    let at = self.memory.len();
                    self.memory.resize(at + t.size(), value.unwrap_or(0.0));
                    let old = self.vars.insert(n.clone(), (at, t.clone(), !constant && part != "var_input"));
                    assert!(old.is_none(), "line {line}: {n} is there twice");
                }
            }
        }
    }

    // ---- expressions ----

    fn expr(&mut self) -> Typed {
        self.level(0)
    }

    fn level(&mut self, n: usize) -> Typed {
        const LEVELS: [&[&str]; 7] = [&["or"], &["xor"], &["and", "&"], &["=", "<>"], &["<", ">", "<=", ">="], &["+", "-"], &["*", "/", "mod"]];
        let Some(ops) = LEVELS.get(n) else { return self.unary() };
        let mut left = self.level(n + 1);
        while let Some(op) = ops.iter().find(|o| self.is(o)) {
            let line = self.line();
            self.next();
            let right = self.level(n + 1);
            left = self.binary(op, left, right, line);
        }
        left
    }

    fn binary(&self, op: &str, (a, ta): Typed, (b, tb): Typed, line: usize) -> Typed {
        let logic = matches!(op, "or" | "xor" | "and" | "&");
        if logic {
            assert!(ta == Ty::Bool && tb == Ty::Bool, "line {line}: {op} between {ta:?} and {tb:?}");
        } else if !(matches!(op, "=" | "<>") && ta == Ty::Bool && tb == Ty::Bool) {
            assert!(ta.is_number() && tb.is_number(), "line {line}: {op} between {ta:?} and {tb:?}");
        }
        let wide = if ta.is_int() && tb.is_int() {
            match (&ta, &tb) {
                (Ty::AnyInt, t) | (t, Ty::AnyInt) => t.clone(),
                (Ty::Int(x, sx), Ty::Int(y, sy)) => {
                    assert!(sx == sy, "line {line}: {op} between a signed and an unsigned number");
                    Ty::Int(*x.max(y), *sx)
                }
                _ => unreachable!(),
            }
        } else if ta == Ty::LReal || tb == Ty::LReal {
            Ty::LReal
        } else if ta == Ty::Real || tb == Ty::Real {
            Ty::Real
        } else {
            Ty::AnyReal
        };
        let whole = wide.is_int();
        let f: fn(f64, f64) -> f64 = match op {
            "or" => f64::max,
            "and" | "&" => f64::min,
            "xor" | "<>" => |a, b| (a != b) as u8 as f64,
            "=" => |a, b| (a == b) as u8 as f64,
            "<" => |a, b| (a < b) as u8 as f64,
            ">" => |a, b| (a > b) as u8 as f64,
            "<=" => |a, b| (a <= b) as u8 as f64,
            ">=" => |a, b| (a >= b) as u8 as f64,
            "+" => |a, b| a + b,
            "-" => |a, b| a - b,
            "*" => |a, b| a * b,
            "/" if whole => |a, b| {
                assert!(b != 0.0, "division by zero");
                (a / b).trunc()
            },
            "/" => |a, b| {
                assert!(b != 0.0, "division by zero");
                a / b
            },
            _ => {
                assert!(whole, "line {line}: MOD needs whole numbers");
                |a, b| {
                    assert!(b != 0.0, "division by zero");
                    a % b
                }
            }
        };
        let e = Expr::Bin(f, Box::new(a), Box::new(b));
        if logic || matches!(op, "=" | "<>" | "<" | ">" | "<=" | ">=") {
            return (e, Ty::Bool);
        }
        (fits(e, &wide, line), wide)
    }

    fn unary(&mut self) -> Typed {
        let line = self.line();
        if self.eat("not") {
            let (e, t) = self.unary();
            assert!(t == Ty::Bool, "line {line}: NOT of {t:?}");
            return (Expr::Un(|x| 1.0 - x, Box::new(e)), t);
        }
        if self.eat("-") {
            let (e, t) = self.unary();
            assert!(t.is_number() && !matches!(t, Ty::Int(_, false)), "line {line}: minus of {t:?}");
            return (Expr::Un(|x| -x, Box::new(e)), t);
        }
        self.atom()
    }

    fn atom(&mut self) -> Typed {
        let line = self.line();
        match self.next() {
            Tok::Num(v, real) => (Expr::Const(v), if real { Ty::AnyReal } else { Ty::AnyInt }),
            Tok::Sym("(") => {
                let e = self.expr();
                self.need(")");
                e
            }
            Tok::Name(n) if n == "true" || n == "false" => (Expr::Const((n == "true") as u8 as f64), Ty::Bool),
            Tok::Name(n) if self.is("(") => self.call(&n, line),
            Tok::Name(n) => {
                let (p, t, _) = self.place(&n, line);
                (Expr::Load(p), t)
            }
            t => panic!("line {line}: {t:?} in an expression"),
        }
    }

    fn call(&mut self, n: &str, line: usize) -> Typed {
        self.need("(");
        let mut args = vec![self.expr()];
        while self.eat(",") {
            args.push(self.expr());
        }
        self.need(")");
        let count = |k: usize| assert!(args.len() == k, "line {line}: {n} takes {k} values");
        if let Some((from, to)) = n.split_once("_to_").and_then(|(a, b)| Some((simple(a)?, simple(b)?))) {
            count(1);
            let (e, t) = args.pop().unwrap();
            assert!(from.takes(&t), "line {line}: {n} of {t:?}");
            let whole = to.is_int() && !from.is_int() && from != Ty::Bool;
            // Half goes away from zero, as in CODESYS.
            let e = if to == Ty::Bool { Expr::Un(|x| (x != 0.0) as u8 as f64, Box::new(e)) } else if whole { Expr::Un(f64::round, Box::new(e)) } else { e };
            return (fits(e, &to, line), to);
        }
        let one: Option<fn(f64) -> f64> = match n {
            "abs" => Some(f64::abs),
            "sqrt" => Some(f64::sqrt),
            "sin" => Some(f64::sin),
            "cos" => Some(f64::cos),
            _ => None,
        };
        if let Some(f) = one {
            count(1);
            let (e, t) = args.pop().unwrap();
            assert!(t.is_number(), "line {line}: {n} of {t:?}");
            return (Expr::Un(f, Box::new(e)), t);
        }
        let two: Option<fn(f64, f64) -> f64> = match n {
            "min" => Some(f64::min),
            "max" => Some(f64::max),
            _ => None,
        };
        if let Some(f) = two {
            count(2);
            let (b, tb) = args.pop().unwrap();
            let (a, ta) = args.pop().unwrap();
            // The type rules of a sum hold here as well.
            let (_, t) = self.binary("+", (Expr::Const(0.0), ta), (Expr::Const(0.0), tb), line);
            return (Expr::Bin(f, Box::new(a), Box::new(b)), t);
        }
        if n == "limit" {
            count(3);
            let mut t = Ty::AnyInt;
            for a in &args {
                t = self.binary("+", (Expr::Const(0.0), t), (Expr::Const(0.0), a.1.clone()), line).1;
            }
            let [a, b, c] = args.try_into().ok().unwrap();
            return (Expr::Limit(Box::new([a.0, b.0, c.0])), t);
        }
        panic!("line {line}: unknown function {n}");
    }

    /// A variable with its fields and indices.
    fn place(&mut self, n: &str, line: usize) -> (Place, Ty, bool) {
        let (base, mut t, writable) = self.vars.get(n).cloned().unwrap_or_else(|| panic!("line {line}: unknown variable {n}"));
        let mut p = Place { base, at: Vec::new() };
        loop {
            if self.eat(".") {
                let f = self.name();
                let Ty::Struct(fields) = &t else { panic!("line {line}: {n} has no field {f}") };
                let k = fields.iter().position(|x| x.0 == f).unwrap_or_else(|| panic!("line {line}: {n} has no field {f}"));
                p.base += fields[..k].iter().map(|f| f.1.size()).sum::<usize>();
                let inner = fields[k].1.clone();
                t = inner;
            } else if self.eat("[") {
                loop {
                    let (e, ti) = self.expr();
                    assert!(ti.is_int(), "line {line}: index of type {ti:?}");
                    let Ty::Array(lo, hi, inner) = t else { panic!("line {line}: {n} is no array") };
                    p.at.push((e, lo, hi, inner.size(), line));
                    t = (*inner).clone();
                    if !self.eat(",") {
                        break;
                    }
                }
                self.need("]");
            } else {
                return (p, t, writable);
            }
        }
    }

    // ---- statements ----

    fn until(&mut self, ends: &[&str]) -> Vec<Do> {
        let mut out = Vec::new();
        while !ends.iter().any(|e| self.is(e)) {
            assert!(*self.peek() != Tok::End, "{ends:?} is missing at the end");
            if !self.eat(";") {
                out.push(self.statement());
            }
        }
        out
    }

    fn condition(&mut self) -> Expr {
        let line = self.line();
        let (e, t) = self.expr();
        assert!(t == Ty::Bool, "line {line}: a condition of type {t:?}");
        e
    }

    fn statement(&mut self) -> Do {
        let line = self.line();
        let n = self.name();
        let done = match n.as_str() {
            "if" => {
                let mut list = Vec::new();
                loop {
                    let c = self.condition();
                    self.need("then");
                    list.push((c, self.until(&["elsif", "else", "end_if"])));
                    if !self.eat("elsif") {
                        break;
                    }
                }
                let other = if self.eat("else") { self.until(&["end_if"]) } else { Vec::new() };
                self.need("end_if");
                Do::If(list, other)
            }
            "case" => {
                let (e, t) = self.expr();
                assert!(t.is_int(), "line {line}: CASE of {t:?}");
                self.need("of");
                let (mut list, mut other) = (Vec::new(), Vec::new());
                while !self.eat("end_case") {
                    if self.eat("else") {
                        other = self.until(&["end_case"]);
                        continue;
                    }
                    let mut labels = Vec::new();
                    loop {
                        let lo = self.constant();
                        let hi = if self.eat("..") { self.constant() } else { lo };
                        assert!(!list.iter().any(|(l, _): &(Vec<(f64, f64)>, _)| l.iter().any(|(a, b)| *a <= hi && lo <= *b)), "line {}: case {lo} is there twice", self.line());
                        labels.push((lo, hi));
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.need(":");
                    let mut body = Vec::new();
                    while !self.is("end_case") && !self.is("else") && !self.at_label() {
                        if !self.eat(";") {
                            body.push(self.statement());
                        }
                    }
                    list.push((labels, body));
                }
                Do::Case(e, list, other)
            }
            "for" => {
                let v = self.name();
                let (p, t, writable) = self.place(&v, line);
                assert!(p.at.is_empty() && t.is_int() && writable, "line {line}: {v} cannot count");
                self.need(":=");
                let (from, _) = self.expr();
                self.need("to");
                let (to, _) = self.expr();
                let by = if self.eat("by") { self.constant() } else { 1.0 };
                self.need("do");
                let body = self.until(&["end_for"]);
                self.need("end_for");
                Do::For(p.base, from, to, by, body)
            }
            "while" => {
                let c = self.condition();
                self.need("do");
                let body = self.until(&["end_while"]);
                self.need("end_while");
                Do::While(c, body)
            }
            "exit" => Do::Exit,
            "continue" => Do::Continue,
            _ => {
                let (p, t, writable) = self.place(&n, line);
                assert!(writable, "line {line}: {n} is an input or a constant");
                self.need(":=");
                if matches!(t, Ty::Struct(_) | Ty::Array(..)) {
                    let from = self.name();
                    let (q, u, _) = self.place(&from, line);
                    assert!(t == u, "line {line}: {n} and {from} have different types");
                    Do::Copy(p, q, t.size())
                } else {
                    let (e, v) = self.expr();
                    assert!(t.takes(&v), "line {line}: {v:?} does not fit into {n} of type {t:?}");
                    Do::Set(p, fits(e, &t, line))
                }
            }
        };
        if matches!(done, Do::Set(..) | Do::Copy(..) | Do::Exit | Do::Continue) {
            self.need(";");
        }
        done
    }

    /// The next words are labels of a CASE: numbers or constants before a colon.
    fn at_label(&self) -> bool {
        let mut i = self.i;
        loop {
            match &self.toks[i].0 {
                Tok::Sym(":") => return i > self.i,
                Tok::Num(..) | Tok::Name(_) | Tok::Sym("," | ".." | "-") => i += 1,
                _ => return false,
            }
        }
    }
}

fn fits(e: Expr, t: &Ty, line: usize) -> Expr {
    match t {
        Ty::Int(bits, signed) => {
            let half = 2f64.powi(*bits as i32 - 1);
            let (lo, hi) = if *signed { (-half, half - 1.0) } else { (0.0, 2.0 * half - 1.0) };
            Expr::Fits(Box::new(e), lo, hi, line)
        }
        _ => e,
    }
}

/// A function block with its memory.
pub struct Block {
    code: Vec<Do>,
    vars: HashMap<String, (usize, Ty, bool)>,
    m: Vec<f64>,
}

impl Block {
    /// Reads the data types and the block out of the folder `codesys`.
    pub fn load(types: &[String], name: &str) -> Block {
        let read = |f: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("codesys").join(f);
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        };
        let mut p = Parser { toks: Vec::new(), i: 0, types: HashMap::new(), vars: HashMap::new(), memory: Vec::new() };
        types.iter().for_each(|t| p.structure(&read(&format!("{t}.st"))));
        p.block(&read(&format!("{name}.decl.st")));
        p.open(&read(&format!("{name}.impl.st")));
        let mut code = Vec::new();
        while *p.peek() != Tok::End {
            if !p.eat(";") {
                code.push(p.statement());
            }
        }
        Block { code, vars: p.vars, m: p.memory }
    }

    pub fn call(&mut self) {
        run(&self.code, &mut self.m);
    }

    /// Place of a variable like `stVao.bStart` or `fDich[1]`.
    pub fn at(&self, path: &str) -> usize {
        let path = path.to_lowercase();
        let mut parts = path.split(['.', '[']);
        let first = parts.next().unwrap();
        let (mut at, mut t, _) = self.vars.get(first).cloned().unwrap_or_else(|| panic!("the block has no {first}"));
        for part in parts {
            if let Some(i) = part.strip_suffix(']') {
                let Ty::Array(lo, hi, inner) = t else { panic!("{path}: no array") };
                let i: i64 = i.parse().unwrap();
                assert!((lo..=hi).contains(&i), "{path}");
                at += (i - lo) as usize * inner.size();
                t = (*inner).clone();
            } else {
                let Ty::Struct(f) = &t else { panic!("{path}: no structure") };
                let k = f.iter().position(|x| x.0 == part).unwrap_or_else(|| panic!("{path} is missing"));
                at += f[..k].iter().map(|f| f.1.size()).sum::<usize>();
                let inner = f[k].1.clone();
                t = inner;
            }
        }
        at
    }

    pub fn set(&mut self, path: &str, v: f64) {
        let at = self.at(path);
        self.m[at] = v;
    }
    pub fn get(&self, path: &str) -> f64 {
        self.m[self.at(path)]
    }
}

// ---- both programs side by side ----

/// Stands for the built-in program and checks the CODESYS block against it.
pub struct Twin {
    spec: &'static Spec,
    rust: Box<dyn Program>,
    st: Block,
    inputs: Vec<(u8, usize)>,
    outputs: Vec<(u8, usize)>,
    entries: Vec<(usize, usize)>,
    reports: Vec<(String, usize)>,
    axes: [usize; 6],
    goals: [usize; 3],
    dt: usize,
    running: usize,
    cycles: u64,
    trail: std::collections::VecDeque<String>,
    /// Results on their way to the machine.
    late: std::collections::VecDeque<(Bits, Option<[Goal; 3]>)>,
}

impl Twin {
    pub fn new(spec: &'static Spec, lag: usize) -> Twin {
        let tag = spec.tag;
        let mut st = Block::load(&["Vao", "Ra", "CongThuc", "TrangThai"].map(|n| format!("ST_{n}{tag}")), &format!("FB_{tag}"));
        st.set("bIoOk", 1.0);
        let inputs = (1..).zip(PANEL_IN.iter().chain(spec.inputs)).map(|(n, w)| (n, st.at(&format!("stVao.b{}", w.var)))).collect();
        let outputs = (1..).zip(spec.outputs).map(|(n, w)| (n, st.at(&format!("stRa.b{}", w.var)))).collect();
        let entries = spec.entries.iter().enumerate().filter(|(_, e)| e.plc()).map(|(i, e)| (i, st.at(&format!("stCongThuc.{}", e.var)))).collect();
        let mut names = vec!["nRunning".to_string(), "nErrorID".into()];
        names.extend(spec.stations.iter().map(|s| format!("nStep{}", s.var)));
        names.extend(spec.counters.iter().map(|c| format!("n{}", c.var)));
        let reports = names.into_iter().map(|n| (n.clone(), st.at(&format!("stTrangThai.{n}")))).collect();
        let axes = ["fViTri[1]", "fViTri[2]", "fViTri[3]", "bSanSang[1]", "bDangChay[1]", "fDich[1]"].map(|n| st.at(n));
        let goals = ["fDich[1]", "fTocDo[1]", "fGiaToc[1]"].map(|n| st.at(n));
        Twin { dt: st.at("fDt"), running: st.at("bChay"), spec, rust: (spec.program)(), st, inputs, outputs, entries, reports, axes, goals, cycles: 0, trail: Default::default(), late: std::iter::repeat_n((Bits::default(), None), lag).collect() }
    }
}

impl Program for Twin {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let m = &mut self.st.m;
        m[self.dt] = dt;
        self.inputs.iter().for_each(|&(n, at)| m[at] = inp.get(n) as u8 as f64);
        self.entries.iter().for_each(|&(i, at)| m[at] = r[i]);
        for (i, a) in axes.iter().enumerate() {
            m[self.axes[0] + i] = a.pos;
            m[self.axes[3] + i] = a.ready as u8 as f64;
            m[self.axes[4] + i] = a.moving as u8 as f64;
        }
        self.st.call();
        let (out, goals) = self.rust.step(dt, inp, axes, r);
        self.cycles += 1;
        let m = &self.st.m;
        let mut wrong = Vec::new();
        for &(n, at) in &self.outputs {
            if out.get(n) != (m[at] != 0.0) {
                wrong.push(format!("output {}: built-in {}, ST {}", self.spec.output(n).var, out.get(n), m[at] != 0.0));
            }
        }
        let report = self.rust.report();
        assert_eq!(report.len(), self.reports.len());
        for (v, (name, at)) in report.iter().zip(&self.reports) {
            if *v as f64 != m[*at] {
                wrong.push(format!("{name}: built-in {v}, ST {}", m[*at]));
            }
        }
        assert_eq!(goals.is_some(), report[0] != 0, "the program gives goals exactly while it runs");
        if goals.is_some() != (m[self.running] != 0.0) {
            wrong.push(format!("running: built-in {}, ST {}", goals.is_some(), m[self.running]));
        }
        for (i, g) in goals.iter().flatten().enumerate() {
            for (what, v, at) in [("fDich", g.pos, self.goals[0]), ("fTocDo", g.vel, self.goals[1]), ("fGiaToc", g.acc, self.goals[2])] {
                if (v - m[at + i]).abs() > 1e-6 * v.abs().max(1.0) {
                    wrong.push(format!("{what}[{}]: built-in {v}, ST {}", i + 1, m[at + i]));
                }
            }
        }
        let now = format!("cycle {} ({:.3} s): inputs {:#b}, built-in {report:?}, ST {:?}", self.cycles, self.cycles as f64 * dt, inp.0, self.reports.iter().map(|r| m[r.1]).collect::<Vec<_>>());
        if self.trail.back().is_none_or(|b| b.split_once("): ").map(|x| x.1) != now.split_once("): ").map(|x| x.1)) {
            self.trail.push_back(now);
            if self.trail.len() > 6 {
                self.trail.pop_front();
            }
        }
        if !wrong.is_empty() {
            self.trail.iter().for_each(|t| eprintln!("{t}"));
            panic!("FB_{} differs in cycle {}:\n{}", self.spec.tag, self.cycles, wrong.join("\n"));
        }
        self.late.push_back((out, goals));
        self.late.pop_front().unwrap()
    }

    fn report(&self) -> Vec<u16> {
        self.rust.report()
    }
}

// The memory has no pointers into other threads; the blocks stay in their test.
unsafe impl Send for Twin {}

/// The checker itself, on a block that ran on a real CODESYS or was compared before.
#[test]
fn the_checker_runs_the_block_of_the_pick_and_place_machine() {
    use crate::pick::{Auto, In, Machine, Recipe};
    use crate::station::{Plant, Station};
    struct Pick {
        s: Station<Machine>,
        d: Vec<crate::drive::Drive>,
    }
    let d = crate::config::Config::default().pick.axes.iter().map(crate::drive::Drive::new).collect();
    let mut g = Pick { s: Station::new(Machine::new(), Recipe::default()), d };
    let mut st = Block::load(&["ST_VaoPick", "ST_RaPick", "ST_CongThucPick", "ST_TrangThaiPick"].map(String::from), "FB_PickPlace");
    st.set("bIoOk", 1.0);
    let names = "fColumns fRows fPitchX fPitchY fPickX fPickY fPickZ fPlaceX fPlaceY fPlaceZ fRejectX fRejectY fSafeZ fVacuumTime fXyVel fXyAcc fZVel fZAcc";
    for (n, v) in names.split(' ').zip(g.s.machine.entries(&Recipe::default())) {
        st.set(&format!("stCongThuc.{n}"), v);
    }
    let mut auto = Auto::new();
    let mut t = 0.0;
    for k in 0..30_000 {
        if k == 100 {
            g.s.click(In::Start);
        }
        let inp = g.s.inputs();
        let axes = std::array::from_fn(|i| Axis { pos: g.d[i].pos - g.d[i].offset, ready: g.d[i].power == crate::drive::Power::Enabled, moving: g.d[i].vel.abs() > 0.5 });
        let (out, goals) = auto.step(0.004, inp, axes, &Recipe::default());
        for (i, _) in crate::pick::INPUTS {
            st.set(&format!("stVao.b{i:?}"), inp.input(i) as u8 as f64);
        }
        st.set("fDt", 0.004);
        for (i, a) in axes.iter().enumerate() {
            st.set(&format!("fViTri[{}]", i + 1), a.pos);
            st.set(&format!("bSanSang[{}]", i + 1), a.ready as u8 as f64);
            st.set(&format!("bDangChay[{}]", i + 1), a.moving as u8 as f64);
        }
        st.call();
        for (o, _) in crate::pick::OUTPUTS {
            assert_eq!(out.output(o), st.get(&format!("stRa.b{o:?}")) != 0.0, "cycle {k}: {o:?}");
        }
        for (i, goal) in goals.iter().enumerate() {
            assert!(goal.is_none_or(|w| w.pos == st.get(&format!("fDich[{}]", i + 1))), "cycle {k}");
        }
        assert_eq!([auto.status.step[0], auto.status.step[1], auto.status.good].map(f64::from), ["nStepHead", "nStepTray", "nGood"].map(|n| st.get(&format!("stTrangThai.{n}"))), "cycle {k}");
        t += 0.004;
        g.s.run(g.d.iter_mut().collect(), t);
    }
    assert!(auto.status.trays >= 1);
}

#[test]
#[should_panic(expected = "does not fit into")]
fn the_checker_refuses_narrowing() {
    let mut p = Parser { toks: Vec::new(), i: 0, types: HashMap::new(), vars: HashMap::new(), memory: Vec::new() };
    p.block("FUNCTION_BLOCK a VAR n : UINT; f : LREAL; END_VAR");
    p.open("n := f;");
    p.statement();
}
