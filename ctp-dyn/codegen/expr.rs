/// 极简整数常量算术表达式求值器（用于 `[80 + 1]` 等数组长度及枚举值）
pub fn eval_const_i64(expr: &str) -> Result<i64, String> {
    let tokens = tokenize_expr(expr)?;
    let mut pos = 0;
    let val = parse_bitwise_or(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return Err(format!("常量表达式存在多余 token: `{}`", expr));
    }
    Ok(val)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ExprTok {
    Int(i64),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Shl,
    Shr,
    BitOr,
    BitAnd,
    LParen,
    RParen,
}

fn tokenize_expr(input: &str) -> Result<Vec<ExprTok>, String> {
    let mut out = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            if c == '0' && i + 1 < bytes.len() && matches!(bytes[i + 1] as char, 'x' | 'X') {
                i += 2;
                let hex_start = i;
                while i < bytes.len() && (bytes[i] as char).is_ascii_hexdigit() {
                    i += 1;
                }
                let val = i64::from_str_radix(&input[hex_start..i], 16)
                    .map_err(|e| format!("无效十六进制常量 `{}`: {}", &input[start..i], e))?;
                skip_int_suffix(bytes, &mut i);
                out.push(ExprTok::Int(val));
            } else {
                while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                    i += 1;
                }
                let val = input[start..i]
                    .parse::<i64>()
                    .map_err(|e| format!("无效整数常量 `{}`: {}", &input[start..i], e))?;
                skip_int_suffix(bytes, &mut i);
                out.push(ExprTok::Int(val));
            }
            continue;
        }
        match c {
            '+' => {
                out.push(ExprTok::Plus);
                i += 1;
            }
            '-' => {
                out.push(ExprTok::Minus);
                i += 1;
            }
            '*' => {
                out.push(ExprTok::Star);
                i += 1;
            }
            '/' => {
                out.push(ExprTok::Slash);
                i += 1;
            }
            '%' => {
                out.push(ExprTok::Percent);
                i += 1;
            }
            '|' => {
                out.push(ExprTok::BitOr);
                i += 1;
            }
            '&' => {
                out.push(ExprTok::BitAnd);
                i += 1;
            }
            '(' => {
                out.push(ExprTok::LParen);
                i += 1;
            }
            ')' => {
                out.push(ExprTok::RParen);
                i += 1;
            }
            '<' if i + 1 < bytes.len() && bytes[i + 1] == b'<' => {
                out.push(ExprTok::Shl);
                i += 2;
            }
            '>' if i + 1 < bytes.len() && bytes[i + 1] == b'>' => {
                out.push(ExprTok::Shr);
                i += 2;
            }
            _ => return Err(format!("不支持的常量表达式字符 `{}` in `{}`", c, input)),
        }
    }
    Ok(out)
}

fn skip_int_suffix(bytes: &[u8], i: &mut usize) {
    while *i < bytes.len() && matches!(bytes[*i] as char, 'u' | 'U' | 'l' | 'L') {
        *i += 1;
    }
}

fn parse_bitwise_or(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    let mut lhs = parse_bitwise_and(toks, pos)?;
    while matches!(toks.get(*pos), Some(ExprTok::BitOr)) {
        *pos += 1;
        lhs |= parse_bitwise_and(toks, pos)?;
    }
    Ok(lhs)
}

fn parse_bitwise_and(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    let mut lhs = parse_shift(toks, pos)?;
    while matches!(toks.get(*pos), Some(ExprTok::BitAnd)) {
        *pos += 1;
        lhs &= parse_shift(toks, pos)?;
    }
    Ok(lhs)
}

fn parse_shift(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    let mut lhs = parse_add(toks, pos)?;
    loop {
        match toks.get(*pos) {
            Some(ExprTok::Shl) => {
                *pos += 1;
                lhs <<= parse_add(toks, pos)?;
            }
            Some(ExprTok::Shr) => {
                *pos += 1;
                lhs >>= parse_add(toks, pos)?;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_add(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    let mut lhs = parse_mul(toks, pos)?;
    loop {
        match toks.get(*pos) {
            Some(ExprTok::Plus) => {
                *pos += 1;
                lhs += parse_mul(toks, pos)?;
            }
            Some(ExprTok::Minus) => {
                *pos += 1;
                lhs -= parse_mul(toks, pos)?;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_mul(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    let mut lhs = parse_unary(toks, pos)?;
    loop {
        match toks.get(*pos) {
            Some(ExprTok::Star) => {
                *pos += 1;
                lhs *= parse_unary(toks, pos)?;
            }
            Some(ExprTok::Slash) => {
                *pos += 1;
                let rhs = parse_unary(toks, pos)?;
                if rhs == 0 {
                    return Err("常量表达式除以 0".to_string());
                }
                lhs /= rhs;
            }
            Some(ExprTok::Percent) => {
                *pos += 1;
                let rhs = parse_unary(toks, pos)?;
                if rhs == 0 {
                    return Err("常量表达式取模 0".to_string());
                }
                lhs %= rhs;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_unary(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    match toks.get(*pos) {
        Some(ExprTok::Plus) => {
            *pos += 1;
            parse_unary(toks, pos)
        }
        Some(ExprTok::Minus) => {
            *pos += 1;
            Ok(-parse_unary(toks, pos)?)
        }
        _ => parse_primary(toks, pos),
    }
}

fn parse_primary(toks: &[ExprTok], pos: &mut usize) -> Result<i64, String> {
    match toks.get(*pos) {
        Some(ExprTok::Int(v)) => {
            *pos += 1;
            Ok(*v)
        }
        Some(ExprTok::LParen) => {
            *pos += 1;
            let v = parse_bitwise_or(toks, pos)?;
            if !matches!(toks.get(*pos), Some(ExprTok::RParen)) {
                return Err("常量表达式缺少右括号 `)`".to_string());
            }
            *pos += 1;
            Ok(v)
        }
        other => Err(format!("常量表达式语法错误，意外 token: {:?}", other)),
    }
}
