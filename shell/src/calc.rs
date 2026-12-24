//! Calculator: keeps the typed expression and evaluates it with the usual
//! precedence (× ÷ before + −), like the Android and iOS calculators.

#[derive(Default, Clone)]
pub struct Calc {
    /// What the user typed, with the display symbols (× ÷ −)
    pub expr: String,
    /// Live preview of the result, or the final result after "="
    pub result: String,
    /// "=" was pressed: the next digit starts a new expression
    done: bool,
    /// Angles in radians (degrees when off)
    pub rad: bool,
    /// The last sums, newest first
    pub history: Vec<(String, String)>,
}

/// What the science keys write, as one piece
const FUNCS: [&str; 5] = ["sin(", "cos(", "tan(", "ln(", "log("];

fn is_op(c: char) -> bool {
    matches!(c, '+' | '−' | '×' | '÷')
}

impl Calc {
    fn reset(&mut self) {
        self.expr.clear();
        self.result.clear();
        self.done = false;
    }

    /// A sum of the history: its result, to go on from
    pub fn use_sum(&mut self, i: usize) {
        if let Some((_, r)) = self.history.get(i) {
            self.expr = r.clone();
            self.result.clear();
            self.done = false;
        }
    }

    /// A new value after a result starts a new sum
    fn begin(&mut self) {
        if self.done {
            self.reset();
        }
    }

    pub fn key(&mut self, k: &str) {
        match k {
            "AC" => self.reset(),
            "⌫" => {
                if self.done {
                    self.reset();
                } else {
                    match FUNCS.iter().find(|f| self.expr.ends_with(**f)) {
                        Some(f) => self.expr.truncate(self.expr.len() - f.len()),
                        None => {
                            self.expr.pop();
                        }
                    }
                }
            }
            "=" => {
                if self.expr.is_empty() || self.done {
                    return;
                }
                if let Some(v) = eval_in(&self.expr, self.rad) {
                    self.result = format_num(v);
                    if self.expr != self.result {
                        self.history.insert(0, (self.expr.clone(), self.result.clone()));
                        self.history.truncate(20);
                    }
                    self.expr = self.result.clone();
                    self.done = true;
                    return;
                } else if !self.expr.is_empty() {
                    self.result = "Error".into();
                    return;
                }
            }
            "±" => self.negate(),
            "rad" => self.rad = !self.rad,
            // one key: opens a bracket, or closes the one that is open
            "( )" => {
                self.begin();
                let open = self.expr.matches('(').count() > self.expr.matches(')').count();
                let ready = self.expr.chars().last().is_some_and(|c| !is_op(c) && !matches!(c, '(' | '√' | '^'));
                self.expr.push(if open && ready { ')' } else { '(' });
            }
            "sin" | "cos" | "tan" | "ln" | "log" => {
                self.begin();
                self.expr.push_str(k);
                self.expr.push('(');
            }
            "π" | "√" => {
                self.begin();
                self.expr.push_str(k);
            }
            "²" | "!" | "^" => {
                self.done = false;
                if self.expr.chars().last().is_some_and(|c| c.is_ascii_digit() || matches!(c, ')' | 'π' | '²' | '!')) {
                    self.expr.push_str(k);
                }
            }
            "%" => {
                // Percent of the last number: 50% -> 0.5
                let (head, num) = self.split_last();
                if let Ok(v) = num.parse::<f64>() {
                    self.expr = format!("{head}{}", format_num(v / 100.0));
                }
                self.done = false;
            }
            "+" | "−" | "×" | "÷" => {
                self.done = false;
                let op = k.chars().next().unwrap();
                match self.expr.chars().last() {
                    None => {
                        if op == '−' {
                            self.expr.push('−');
                        }
                    }
                    Some('(' | '√' | '^') => {
                        if op == '−' {
                            self.expr.push('−');
                        }
                    }
                    // Replace an operator typed twice
                    Some(c) if is_op(c) => {
                        let before = self.expr.chars().rev().nth(1);
                        if before.is_some_and(|c| !matches!(c, '(' | '√' | '^')) {
                            self.expr.pop();
                            self.expr.push(op);
                        }
                    }
                    Some('.') => {
                        self.expr.pop();
                        self.expr.push(op);
                    }
                    Some(_) => self.expr.push(op),
                }
            }
            "." => {
                if self.done {
                    self.reset();
                }
                let (_, num) = self.split_last();
                if !num.contains('.') && !self.expr.ends_with([')', '²', '!', 'π']) {
                    if num.is_empty() || num == "−" {
                        self.expr.push('0');
                    }
                    self.expr.push('.');
                }
            }
            d if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) => {
                if self.done {
                    self.reset();
                }
                let (_, num) = self.split_last();
                // No leading zeros like "007"
                if num == "0" {
                    self.expr.pop();
                } else if num == "−0" {
                    self.expr.pop();
                }
                if self.expr.chars().count() < 40 {
                    self.expr.push_str(d);
                }
            }
            _ => {}
        }
        self.preview();
    }

    /// Splits "12+3.5" into ("12+", "3.5")
    fn split_last(&self) -> (String, String) {
        let chars: Vec<char> = self.expr.chars().collect();
        let mut i = chars.len();
        while i > 0 && !is_op(chars[i - 1]) && !matches!(chars[i - 1], '(' | '√' | '^') {
            i -= 1;
        }
        // A minus at the start, or right after another operator, is a sign
        if i > 0 && chars[i - 1] == '−' && (i == 1 || is_op(chars[i - 2]) || chars[i - 2] == '(') {
            i -= 1;
        }
        (chars[..i].iter().collect(), chars[i..].iter().collect())
    }

    fn negate(&mut self) {
        let (head, num) = self.split_last();
        if num.is_empty() {
            return;
        }
        self.expr = match num.strip_prefix('−') {
            Some(rest) => format!("{head}{rest}"),
            None => format!("{head}−{num}"),
        };
        self.done = false;
    }

    fn preview(&mut self) {
        self.result = match eval_in(&self.expr, self.rad) {
            // Show a preview only once there is an operation to preview
            Some(v) if self.expr.chars().skip(1).any(|c| is_op(c) || !(c.is_ascii_digit() || matches!(c, '.' | 'e'))) || self.expr.starts_with(['√', 'π']) => format_num(v),
            _ => String::new(),
        };
    }
}

/// Evaluates "12+3×4" → 24. None when incomplete or invalid (division by zero).
#[cfg(test)]
pub fn eval(expr: &str) -> Option<f64> {
    eval_in(expr, false)
}

/// The same, with the angles of sin, cos and tan in radians or in degrees
pub fn eval_in(expr: &str, rad: bool) -> Option<f64> {
    let mut p = Parser { s: expr.chars().collect(), i: 0, rad, depth: 0 };
    let v = p.sum()?;
    (p.i == p.s.len() && v.is_finite()).then_some(v)
}

struct Parser {
    s: Vec<char>,
    i: usize,
    rad: bool,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let y = self.peek() == Some(c);
        self.i += y as usize;
        y
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('−') {
                v -= self.product()?;
            } else {
                return Some(v);
            }
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.signed()?;
        loop {
            if self.eat('×') {
                v *= self.signed()?;
            } else if self.eat('÷') {
                let b = self.signed()?;
                if b == 0.0 {
                    return None;
                }
                v /= b;
            } else if self.peek().is_some_and(|c| !matches!(c, '+' | '−' | ')')) {
                // 2π, 3(4+1), 2√9
                v *= self.power()?;
            } else {
                return Some(v);
            }
        }
    }

    fn signed(&mut self) -> Option<f64> {
        if self.eat('−') { Some(-self.power()?) } else { self.power() }
    }

    fn power(&mut self) -> Option<f64> {
        let mut v = self.atom()?;
        loop {
            if self.eat('²') {
                v *= v;
            } else if self.eat('!') {
                if v < 0.0 || v.fract() != 0.0 || v > 170.0 {
                    return None;
                }
                v = (1..=v as u32).map(f64::from).product();
            } else if self.eat('^') {
                return Some(v.powf(self.signed()?));
            } else {
                return Some(v);
            }
        }
    }

    fn atom(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 60 {
            return None;
        }
        let v = self.atom_in();
        self.depth -= 1;
        v
    }

    fn atom_in(&mut self) -> Option<f64> {
        if self.eat('π') {
            return Some(std::f64::consts::PI);
        }
        if self.eat('√') {
            let v = self.atom()?;
            return (v >= 0.0).then(|| v.sqrt());
        }
        if self.eat('(') {
            let v = self.sum()?;
            // a bracket still open at the end closes by itself
            return (self.eat(')') || self.i == self.s.len()).then_some(v);
        }
        for f in FUNCS {
            let n = f.chars().count();
            if self.s[self.i..].iter().take(n).copied().eq(f.chars()) {
                // the bracket belongs to the name: the atom after it
                self.i += n - 1;
                let x = self.atom()?;
                let a = if self.rad { x } else { x.to_radians() };
                let v = match f {
                    "sin(" => a.sin(),
                    "cos(" => a.cos(),
                    "tan(" if a.cos().abs() < 1e-12 => return None,
                    "tan(" => a.tan(),
                    "ln(" => x.ln(),
                    _ => x.log10(),
                };
                // sin(180) is 0, not 1.2e-16
                return Some(if v.abs() < 1e-14 { 0.0 } else { v });
            }
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.i += 1;
        }
        let mut n: String = self.s[start..self.i].iter().collect();
        // a big result used again: 1e20, 1.5e−9
        if !n.is_empty() && self.peek() == Some('e') {
            self.i += 1;
            n.push('e');
            if self.eat('−') {
                n.push('-');
            }
            while let Some(c) = self.peek().filter(char::is_ascii_digit) {
                n.push(c);
                self.i += 1;
            }
        }
        n.parse().ok()
    }
}

/// 0.1+0.2 shows "0.3", big and tiny numbers in scientific notation
pub fn format_num(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    let s = if !(1e-9..1e15).contains(&a) {
        let s = format!("{v:.6e}");
        // 1.500000e3 -> 1.5e3
        match s.split_once('e') {
            Some((m, e)) => {
                let m = m.trim_end_matches('0').trim_end_matches('.');
                format!("{m}e{e}")
            }
            None => s,
        }
    } else {
        let s = format!("{v:.10}");
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        if s == "-0" { "0".into() } else { s }
    };
    s.replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(keys: &[&str]) -> Calc {
        let mut c = Calc::default();
        for k in keys {
            c.key(k);
        }
        c
    }

    #[test]
    fn precedence() {
        assert_eq!(eval("2+3×4"), Some(14.0));
        assert_eq!(eval("10−4÷2"), Some(8.0));
        assert_eq!(eval("−3×−2"), Some(6.0));
        assert_eq!(eval("1÷0"), None);
        assert_eq!(eval("2+"), None);
    }

    #[test]
    fn typing() {
        let c = run(&["1", "2", "+", "3", "="]);
        assert_eq!(c.result, "15");
        let c = run(&["0", ".", "1", "+", "0", ".", "2", "="]);
        assert_eq!(c.result, "0.3");
        let c = run(&["5", "+", "×", "2"]);
        assert_eq!(c.expr, "5×2");
        assert_eq!(c.result, "10");
        let c = run(&["0", "0", "7"]);
        assert_eq!(c.expr, "7");
        let c = run(&["1", "÷", "0", "="]);
        assert_eq!(c.result, "Error");
    }

    #[test]
    fn sign_and_percent() {
        let c = run(&["5", "±"]);
        assert_eq!(c.expr, "−5");
        let c = run(&["2", "0", "0", "×", "5", "0", "%", "="]);
        assert_eq!(c.result, "100");
        let c = run(&["9", "−", "3", "±", "="]);
        assert_eq!(c.result, "12");
    }

    #[test]
    fn after_equals() {
        let c = run(&["2", "×", "3", "=", "+", "1", "="]);
        assert_eq!(c.result, "7");
        let c = run(&["2", "×", "3", "=", "4"]);
        assert_eq!(c.expr, "4");
    }

    #[test]
    fn brackets_and_science() {
        assert_eq!(eval("2×(3+4)"), Some(14.0));
        assert_eq!(eval("2(3+4"), Some(14.0));
        assert_eq!(eval("√9+3²"), Some(12.0));
        assert_eq!(eval("−3²"), Some(-9.0));
        assert_eq!(eval("2^3^2"), Some(512.0));
        assert_eq!(eval("5!"), Some(120.0));
        assert_eq!(eval("sin(30)").map(format_num), Some("0.5".into()));
        assert_eq!(eval("cos(60)×2").map(format_num), Some("1".into()));
        assert_eq!(eval("log(1000)").map(format_num), Some("3".into()));
        assert_eq!(eval("tan(90)"), None);
        assert_eq!(eval("√(−4)"), None);
        assert_eq!(eval("1e20+1e20"), Some(2e20));
        assert_eq!(eval(&"(".repeat(5000)), None);
        let c = run(&["2", "×", "( )", "3", "+", "4", "( )", "="]);
        assert_eq!(c.result, "14");
        let c = run(&["sin", "3", "0", "="]);
        assert_eq!(c.result, "0.5");
        let c = run(&["5", "+", "sin", "⌫"]);
        assert_eq!(c.expr, "5+");
        let c = run(&["( )", "+", "×", "5"]);
        assert_eq!(c.expr, "(5");
    }

    #[test]
    fn history() {
        let mut c = run(&["2", "+", "3", "=", "AC", "9", "×", "9", "="]);
        assert_eq!(c.history, [("9×9".to_string(), "81".to_string()), ("2+3".into(), "5".into())]);
        c.use_sum(1);
        c.key("+");
        c.key("1");
        assert_eq!(c.result, "6");
    }

    #[test]
    fn formatting() {
        assert_eq!(format_num(1.0 / 3.0), "0.3333333333");
        assert_eq!(format_num(-2.5), "−2.5");
        assert_eq!(format_num(1e20), "1e20");
    }
}
