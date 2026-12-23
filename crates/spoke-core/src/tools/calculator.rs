#[derive(Debug, Clone, Default)]
pub struct CalculatorState {
    pub expression: String,
    pub result: String,
    pub history: Vec<(String, String)>,
}

impl CalculatorState {
    pub fn push_char(&mut self, c: char) {
        if self.expression.len() < 64 {
            self.expression.push(c);
            self.recompute();
        }
    }

    pub fn backspace(&mut self) {
        self.expression.pop();
        self.recompute();
    }

    pub fn clear(&mut self) {
        self.expression.clear();
        self.result.clear();
    }

    pub fn commit(&mut self) {
        self.recompute();
        if !self.expression.is_empty() && !self.result.is_empty() && !self.result.starts_with("Err")
        {
            self.history
                .insert(0, (self.expression.clone(), self.result.clone()));
            self.history.truncate(8);
            self.expression = self.result.clone();
        }
    }

    pub fn recompute(&mut self) {
        if self.expression.trim().is_empty() {
            self.result.clear();
            return;
        }
        match eval_expression(&self.expression) {
            Ok(val) => {
                if (val - val.round()).abs() < 1e-9 && val.abs() < 1e15 {
                    self.result = format!("{}", val.round() as i64);
                } else {
                    let s = format!("{val:.6}");
                    self.result = s.trim_end_matches('0').trim_end_matches('.').to_string();
                }
            }
            Err(_) => {
                self.result = String::new();
            }
        }
    }
}

/// Safe recursive-descent arithmetic evaluator (+, -, *, /, %, ^, unary -, parentheses).
pub fn eval_expression(input: &str) -> Result<f64, &'static str> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    let val = parse_add_sub(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err("unexpected trailing input");
    }
    if !val.is_finite() {
        return Err("non-finite result");
    }
    Ok(val)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_add_sub(b: &[u8], pos: &mut usize) -> Result<f64, &'static str> {
    let mut left = parse_mul_div(b, pos)?;
    loop {
        skip_ws(b, pos);
        if *pos >= b.len() {
            break;
        }
        match b[*pos] {
            b'+' => {
                *pos += 1;
                left += parse_mul_div(b, pos)?;
            }
            b'-' => {
                *pos += 1;
                left -= parse_mul_div(b, pos)?;
            }
            _ => break,
        }
    }
    Ok(left)
}

fn parse_mul_div(b: &[u8], pos: &mut usize) -> Result<f64, &'static str> {
    let mut left = parse_power(b, pos)?;
    loop {
        skip_ws(b, pos);
        if *pos >= b.len() {
            break;
        }
        match b[*pos] {
            b'*' | b'x' | b'X' => {
                *pos += 1;
                left *= parse_power(b, pos)?;
            }
            b'/' => {
                *pos += 1;
                let right = parse_power(b, pos)?;
                if right == 0.0 {
                    return Err("division by zero");
                }
                left /= right;
            }
            b'%' => {
                *pos += 1;
                let right = parse_power(b, pos)?;
                if right == 0.0 {
                    return Err("modulo by zero");
                }
                left %= right;
            }
            _ => break,
        }
    }
    Ok(left)
}

fn parse_power(b: &[u8], pos: &mut usize) -> Result<f64, &'static str> {
    let base = parse_unary(b, pos)?;
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b'^' {
        *pos += 1;
        let exp = parse_power(b, pos)?;
        Ok(base.powf(exp))
    } else {
        Ok(base)
    }
}

fn parse_unary(b: &[u8], pos: &mut usize) -> Result<f64, &'static str> {
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b'-' {
        *pos += 1;
        Ok(-parse_unary(b, pos)?)
    } else if *pos < b.len() && b[*pos] == b'+' {
        *pos += 1;
        parse_unary(b, pos)
    } else {
        parse_primary(b, pos)
    }
}

fn parse_primary(b: &[u8], pos: &mut usize) -> Result<f64, &'static str> {
    skip_ws(b, pos);
    if *pos >= b.len() {
        return Err("unexpected end");
    }
    if b[*pos] == b'(' {
        *pos += 1;
        let v = parse_add_sub(b, pos)?;
        skip_ws(b, pos);
        if *pos >= b.len() || b[*pos] != b')' {
            return Err("unclosed parenthesis");
        }
        *pos += 1;
        return Ok(v);
    }
    let start = *pos;
    let mut seen_dot = false;
    while *pos < b.len() {
        let ch = b[*pos];
        if ch.is_ascii_digit() {
            *pos += 1;
        } else if ch == b'.' && !seen_dot {
            seen_dot = true;
            *pos += 1;
        } else {
            break;
        }
    }
    if *pos == start {
        return Err("expected number");
    }
    let slice = std::str::from_utf8(&b[start..*pos]).map_err(|_| "invalid utf8")?;
    slice.parse::<f64>().map_err(|_| "invalid number")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculator_evaluates_precedence_and_parentheses() {
        assert_eq!(eval_expression("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(eval_expression("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(eval_expression("2 ^ 3 ^ 2").unwrap(), 512.0);
        assert_eq!(eval_expression("-10 / 4").unwrap(), -2.5);
        assert!(eval_expression("1 / 0").is_err());
    }
}
