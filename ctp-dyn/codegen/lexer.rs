#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String),
    IntLit(String),
    StrLit(String),
    CharLit(String),
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Colon,
    ColonColon,
    Star,
    Amp,
    Eq,
    Tilde,
    Plus,
    Minus,
    Slash,
    Percent,
    Pipe,
    Lt,
    Gt,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub file: String,
    pub line: usize,
    pub doc: String,
}

pub fn tokenize(file: &str, input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut line: usize = 1;
    let mut pending_docs: Vec<String> = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];

        if b.is_ascii_whitespace() {
            if b == b'\n' {
                line += 1;
            }
            i += 1;
            continue;
        }

        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            let comment_raw = input[start..i].trim();
            if !is_separator_comment(comment_raw) {
                let text = comment_raw
                    .strip_prefix("///")
                    .or_else(|| comment_raw.strip_prefix("//"))
                    .unwrap_or(comment_raw)
                    .trim();
                if !text.is_empty() {
                    pending_docs.push(text.to_string());
                }
            }
            continue;
        }

        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let start = i + 2;
            i += 2;
            let mut end = bytes.len();
            while i + 1 < bytes.len() {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    end = i;
                    i += 2;
                    break;
                }
                i += 1;
            }
            let raw = &input[start..end];
            for l in raw.lines() {
                let cleaned = l.trim().trim_start_matches('*').trim();
                if !cleaned.is_empty() && !is_separator_comment(cleaned) {
                    pending_docs.push(cleaned.to_string());
                }
            }
            continue;
        }

        let doc = if pending_docs.is_empty() {
            String::new()
        } else {
            let joined = pending_docs.join("\n");
            pending_docs.clear();
            joined
        };

        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::StrLit(input[start..i].to_string()),
                file: file.to_string(),
                line,
                doc,
            });
            continue;
        }

        if b == b'\'' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::CharLit(input[start..i].to_string()),
                file: file.to_string(),
                line,
                doc,
            });
            continue;
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Ident(input[start..i].to_string()),
                file: file.to_string(),
                line,
                doc,
            });
            continue;
        }

        if b.is_ascii_digit() {
            let start = i;
            if b == b'0' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'x' | b'X') {
                i += 2;
                while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
            } else {
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            while i < bytes.len() && matches!(bytes[i], b'u' | b'U' | b'l' | b'L') {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::IntLit(input[start..i].to_string()),
                file: file.to_string(),
                line,
                doc,
            });
            continue;
        }

        let kind = match b {
            b'{' => {
                i += 1;
                TokenKind::LBrace
            }
            b'}' => {
                i += 1;
                TokenKind::RBrace
            }
            b'(' => {
                i += 1;
                TokenKind::LParen
            }
            b')' => {
                i += 1;
                TokenKind::RParen
            }
            b'[' => {
                i += 1;
                TokenKind::LBracket
            }
            b']' => {
                i += 1;
                TokenKind::RBracket
            }
            b';' => {
                i += 1;
                TokenKind::Semi
            }
            b',' => {
                i += 1;
                TokenKind::Comma
            }
            b':' if i + 1 < bytes.len() && bytes[i + 1] == b':' => {
                i += 2;
                TokenKind::ColonColon
            }
            b':' => {
                i += 1;
                TokenKind::Colon
            }
            b'*' => {
                i += 1;
                TokenKind::Star
            }
            b'&' => {
                i += 1;
                TokenKind::Amp
            }
            b'=' => {
                i += 1;
                TokenKind::Eq
            }
            b'~' => {
                i += 1;
                TokenKind::Tilde
            }
            b'+' => {
                i += 1;
                TokenKind::Plus
            }
            b'-' => {
                i += 1;
                TokenKind::Minus
            }
            b'/' => {
                i += 1;
                TokenKind::Slash
            }
            b'%' => {
                i += 1;
                TokenKind::Percent
            }
            b'|' => {
                i += 1;
                TokenKind::Pipe
            }
            b'<' => {
                i += 1;
                TokenKind::Lt
            }
            b'>' => {
                i += 1;
                TokenKind::Gt
            }
            other => {
                return Err(format!(
                    "{}:{}: 词法错误，无法识别字符 `{}` (0x{:02x})",
                    file, line, other as char, other
                ));
            }
        };

        tokens.push(Token {
            kind,
            file: file.to_string(),
            line,
            doc,
        });
    }

    Ok(tokens)
}

fn is_separator_comment(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() >= 4
        && trimmed
            .bytes()
            .all(|b| matches!(b, b'/' | b'*' | b'-' | b'=' | b'_'))
}
