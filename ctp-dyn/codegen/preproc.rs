use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::encoding::read_text_auto;
use super::expr::eval_const_i64;
use super::ir::{ConstDef, ConstValue};

#[derive(Debug, Default)]
pub struct PreprocOutput {
    pub chunks: Vec<SourceChunk>,
    pub constants: Vec<ConstDef>,
    pub export_macros: HashSet<String>,
}

#[derive(Debug, Clone)]
pub struct SourceChunk {
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone)]
struct CondFrame {
    parent_active: bool,
    branch_active: bool,
    any_taken: bool,
}

pub struct Preprocessor {
    root_dir: PathBuf,
    visited: HashSet<PathBuf>,
    defined: HashMap<String, String>,
    const_seen: HashSet<String>,
    output: PreprocOutput,
}

impl Preprocessor {
    pub fn new(root_dir: PathBuf) -> Self {
        let mut export_macros = HashSet::new();
        for m in [
            "MD_API_EXPORT",
            "TRADER_API_EXPORT",
            "SOPT_MD_API_EXPORT",
            "SOPT_TRADER_API_EXPORT",
            "API_EXPORT",
            "FTDC_API_EXPORT",
        ] {
            export_macros.insert(m.to_string());
        }
        Self {
            root_dir,
            visited: HashSet::new(),
            defined: HashMap::new(),
            const_seen: HashSet::new(),
            output: PreprocOutput {
                export_macros,
                ..Default::default()
            },
        }
    }

    pub fn process_file(&mut self, path: &Path) -> Result<(), String> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if !self.visited.insert(canonical.clone()) {
            return Ok(());
        }

        let text = read_text_auto(&canonical)?;
        let file_name = canonical
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown.h")
            .to_string();

        let current_dir = canonical
            .parent()
            .unwrap_or(&self.root_dir)
            .to_path_buf();

        let mut stack: Vec<CondFrame> = Vec::new();
        let mut out_lines: Vec<String> = Vec::new();
        let mut pending_comment: Vec<String> = Vec::new();
        let mut in_block_comment = false;

        let raw_lines: Vec<&str> = text.lines().collect();
        let mut idx = 0;

        while idx < raw_lines.len() {
            let mut line = raw_lines[idx].to_string();
            while line.ends_with('\\') && idx + 1 < raw_lines.len() {
                line.pop();
                idx += 1;
                line.push_str(raw_lines[idx]);
            }
            idx += 1;

            let trimmed = line.trim();
            let active = stack.last().map(|f| f.branch_active).unwrap_or(true);

            if in_block_comment {
                let ends_block = trimmed.contains("*/");
                if active {
                    out_lines.push(line);
                }
                if ends_block {
                    in_block_comment = false;
                }
                continue;
            }

            if trimmed.starts_with('#') {
                let directive = trimmed[1..].trim_start();
                if let Some(rest) = strip_kw(directive, "if") {
                    let cond = if active { self.eval_if_expr(rest) } else { false };
                    stack.push(CondFrame {
                        parent_active: active,
                        branch_active: active && cond,
                        any_taken: cond,
                    });
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }
                if let Some(rest) = strip_kw(directive, "ifdef") {
                    let sym = rest.split_whitespace().next().unwrap_or("");
                    let cond = active && self.defined.contains_key(sym);
                    stack.push(CondFrame {
                        parent_active: active,
                        branch_active: cond,
                        any_taken: cond,
                    });
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }
                if let Some(rest) = strip_kw(directive, "ifndef") {
                    let sym = rest.split_whitespace().next().unwrap_or("");
                    let cond = active && !self.defined.contains_key(sym);
                    stack.push(CondFrame {
                        parent_active: active,
                        branch_active: cond,
                        any_taken: cond,
                    });
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }
                if let Some(rest) = strip_kw(directive, "elif") {
                    if let Some(f) = stack.last_mut() {
                        if f.parent_active && !f.any_taken {
                            let cond = self.eval_if_expr(rest);
                            f.branch_active = cond;
                            f.any_taken = cond;
                        } else {
                            f.branch_active = false;
                        }
                    }
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }
                if strip_kw(directive, "else").is_some() {
                    if let Some(f) = stack.last_mut() {
                        f.branch_active = f.parent_active && !f.any_taken;
                        f.any_taken = true;
                    }
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }
                if strip_kw(directive, "endif").is_some() {
                    stack.pop();
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }

                if !active {
                    out_lines.push(String::new());
                    continue;
                }

                if let Some(rest) = strip_kw(directive, "include") {
                    pending_comment.clear();
                    if let Some(inc_name) = extract_quoted_include(rest) {
                        if !out_lines.is_empty() {
                            self.output.chunks.push(SourceChunk {
                                file: file_name.clone(),
                                text: out_lines.join("\n"),
                            });
                            out_lines.clear();
                        }
                        let candidate = current_dir.join(&inc_name);
                        let resolved = if candidate.exists() {
                            candidate
                        } else {
                            self.root_dir.join(&inc_name)
                        };
                        if resolved.exists() {
                            self.process_file(&resolved)?;
                        }
                    }
                    continue;
                }

                if let Some(rest) = strip_kw(directive, "define") {
                    let comment = pending_comment.join("\n");
                    pending_comment.clear();
                    self.handle_define(rest, comment);
                    out_lines.push(String::new());
                    continue;
                }

                if let Some(rest) = strip_kw(directive, "undef") {
                    if let Some(sym) = rest.split_whitespace().next() {
                        self.defined.remove(sym);
                    }
                    pending_comment.clear();
                    out_lines.push(String::new());
                    continue;
                }

                pending_comment.clear();
                out_lines.push(String::new());
                continue;
            }

            if !active {
                out_lines.push(String::new());
                continue;
            }

            if let Some(start) = trimmed.find("/*") {
                if !trimmed[start + 2..].contains("*/") {
                    in_block_comment = true;
                }
            }

            if trimmed.starts_with("///") || trimmed.starts_with("//") {
                let text_c = trimmed
                    .strip_prefix("///")
                    .or_else(|| trimmed.strip_prefix("//"))
                    .unwrap_or(trimmed)
                    .trim();
                if !text_c.is_empty() {
                    pending_comment.push(text_c.to_string());
                }
            } else {
                pending_comment.clear();
            }

            out_lines.push(line);
        }

        if !out_lines.is_empty() {
            self.output.chunks.push(SourceChunk {
                file: file_name,
                text: out_lines.join("\n"),
            });
        }

        Ok(())
    }

    pub fn finish(self) -> PreprocOutput {
        self.output
    }

    fn handle_define(&mut self, rest: &str, comment: String) {
        let rest = rest.trim();
        if rest.is_empty() {
            return;
        }
        let mut name_end = 0;
        for (i, ch) in rest.char_indices() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                name_end = i + ch.len_utf8();
            } else {
                break;
            }
        }
        if name_end == 0 {
            return;
        }
        let name = &rest[..name_end];
        let after_name = &rest[name_end..];
        if after_name.starts_with('(') {
            return;
        }

        let raw_val = strip_inline_comment(after_name).trim();
        self.defined.insert(name.to_string(), raw_val.to_string());

        if raw_val.is_empty() {
            if name.contains("EXPORT") {
                self.output.export_macros.insert(name.to_string());
            }
            return;
        }

        if raw_val.contains("__declspec") || raw_val.contains("__attribute__") {
            self.output.export_macros.insert(name.to_string());
            return;
        }

        if let Some(const_val) = parse_macro_const_value(raw_val) {
            if self.const_seen.insert(name.to_string()) {
                self.output.constants.push(ConstDef {
                    name: name.to_string(),
                    value: const_val,
                    comment,
                });
            }
        }
    }

    fn eval_if_expr(&self, expr: &str) -> bool {
        let expr = strip_inline_comment(expr).trim();
        if expr.contains("&&") {
            return expr.split("&&").all(|part| self.eval_if_expr(part));
        }
        if expr.contains("||") {
            return expr.split("||").any(|part| self.eval_if_expr(part));
        }
        if let Some(inner) = expr.strip_prefix('!') {
            return !self.eval_if_expr(inner.trim());
        }
        if let Some(inner) = expr.strip_prefix("defined") {
            let inner = inner.trim();
            let sym = inner
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(inner)
                .trim();
            return self.defined.contains_key(sym);
        }
        if let Some((lhs, rhs)) = expr.split_once('>') {
            return self.resolve_macro_int(lhs.trim()) > self.resolve_macro_int(rhs.trim());
        }
        if let Some((lhs, rhs)) = expr.split_once('<') {
            return self.resolve_macro_int(lhs.trim()) < self.resolve_macro_int(rhs.trim());
        }
        self.resolve_macro_int(expr) != 0
    }

    fn resolve_macro_int(&self, token: &str) -> i64 {
        if let Ok(v) = eval_const_i64(token) {
            return v;
        }
        if let Some(val) = self.defined.get(token) {
            if let Ok(v) = eval_const_i64(val) {
                return v;
            }
        }
        0
    }
}

fn strip_kw<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(kw)?;
    if rest.is_empty()
        || rest
            .chars()
            .next()
            .map(|c| c.is_ascii_whitespace() || c == '(' || c == '"')
            .unwrap_or(false)
    {
        Some(rest.trim())
    } else {
        None
    }
}

fn extract_quoted_include(rest: &str) -> Option<String> {
    let rest = rest.trim();
    if let Some(after_open) = rest.strip_prefix('"') {
        if let Some(end) = after_open.find('"') {
            return Some(after_open[..end].to_string());
        }
    }
    None
}

fn strip_inline_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        if b == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && (bytes[i + 1] == b'/' || bytes[i + 1] == b'*') {
            return &s[..i];
        }
        i += 1;
    }
    s
}

fn parse_macro_const_value(raw: &str) -> Option<ConstValue> {
    let raw = raw.trim();
    if raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 3 {
        let inner = &raw[1..raw.len() - 1];
        if inner.len() == 1 {
            return Some(ConstValue::Char(inner.as_bytes()[0]));
        }
        if let Some(esc) = inner.strip_prefix('\\') {
            if esc.len() == 1 {
                let b = match esc.as_bytes()[0] {
                    b'0' => 0,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'\\' => b'\\',
                    b'\'' => b'\'',
                    other => other,
                };
                return Some(ConstValue::Char(b));
            }
        }
        return None;
    }

    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        return Some(ConstValue::Str(raw[1..raw.len() - 1].to_string()));
    }

    if let Ok(v) = eval_const_i64(raw) {
        return Some(ConstValue::Int(v));
    }

    None
}
