//@ milestone: M2
// A recursive-descent calculator with errors as Result.
enum CalcError {
    Unexpected(usize),
    DivZero,
    Overflow,
    End,
}

// No lifetime parameters in Tier 1: the source is passed to each method.
struct Parser {
    pos: usize,
}

impl Parser {
    fn peek(&self, src: &[u8]) -> Option<u8> {
        let mut p = self.pos;
        while p < src.len() && src[p] == b' ' {
            p += 1;
        }
        if p < src.len() { Some(src[p]) } else { None }
    }

    fn bump(&mut self, src: &[u8]) -> Option<u8> {
        while self.pos < src.len() && src[self.pos] == b' ' {
            self.pos += 1;
        }
        if self.pos < src.len() {
            self.pos += 1;
            Some(src[self.pos - 1])
        } else {
            None
        }
    }

    fn expr(&mut self, src: &[u8]) -> Result<i64, CalcError> {
        let mut v = self.term(src)?;
        loop {
            match self.peek(src) {
                Some(b'+') => {
                    self.bump(src);
                    let r = self.term(src)?;
                    v = add(v, r)?;
                }
                Some(b'-') => {
                    self.bump(src);
                    let r = self.term(src)?;
                    v = add(v, -r)?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn term(&mut self, src: &[u8]) -> Result<i64, CalcError> {
        let mut v = self.atom(src)?;
        loop {
            match self.peek(src) {
                Some(b'*') => {
                    self.bump(src);
                    let r = self.atom(src)?;
                    let av = if v < 0 { -v } else { v };
                    let ar = if r < 0 { -r } else { r };
                    if ar != 0 && av > i64::MAX / ar {
                        return Err(CalcError::Overflow);
                    }
                    v = v * r;
                }
                Some(b'/') => {
                    self.bump(src);
                    let r = self.atom(src)?;
                    if r == 0 {
                        return Err(CalcError::DivZero);
                    }
                    v = v / r;
                }
                _ => return Ok(v),
            }
        }
    }

    fn atom(&mut self, src: &[u8]) -> Result<i64, CalcError> {
        match self.bump(src) {
            Some(b'(') => {
                let v = self.expr(src)?;
                match self.bump(src) {
                    Some(b')') => Ok(v),
                    Some(_) => Err(CalcError::Unexpected(self.pos - 1)),
                    None => Err(CalcError::End),
                }
            }
            Some(b'-') => {
                let v = self.atom(src)?;
                Ok(-v)
            }
            Some(c) if c >= b'0' && c <= b'9' => {
                let mut v = (c - b'0') as i64;
                while self.pos < src.len() && src[self.pos] >= b'0' && src[self.pos] <= b'9' {
                    if v > 100_000_000_000_000 {
                        return Err(CalcError::Overflow);
                    }
                    v = v * 10 + (src[self.pos] - b'0') as i64;
                    self.pos += 1;
                }
                Ok(v)
            }
            Some(_) => Err(CalcError::Unexpected(self.pos - 1)),
            None => Err(CalcError::End),
        }
    }
}

fn add(a: i64, b: i64) -> Result<i64, CalcError> {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) {
        Err(CalcError::Overflow)
    } else {
        Ok(a + b)
    }
}

fn eval(s: &str) -> Result<i64, CalcError> {
    let src = s.as_bytes();
    let mut p = Parser { pos: 0 };
    let v = p.expr(src)?;
    match p.peek(src) {
        None => Ok(v),
        Some(_) => Err(CalcError::Unexpected(p.pos)),
    }
}

fn main() {
    let inputs = ["1 + 2 * 3", "(1 + 2) * 3", "100 / 7 - -3", "2 * (3 + 4) * (5 - 1) / 2",
        "8 / (4 - 4)", "1 + ", "3 $ 4", "999999999999 * 999999999999", "((42))", "7 7"];
    for i in 0..inputs.len() {
        match eval(inputs[i]) {
            Ok(v) => println!("{:<30} = {}", inputs[i], v),
            Err(CalcError::Unexpected(at)) => println!("{:<30} : unexpected input at {}", inputs[i], at),
            Err(CalcError::DivZero) => println!("{:<30} : division by zero", inputs[i]),
            Err(CalcError::Overflow) => println!("{:<30} : overflow", inputs[i]),
            Err(CalcError::End) => println!("{:<30} : unexpected end", inputs[i]),
        }
    }
}
