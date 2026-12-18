use std::collections::HashSet;

use super::expr::eval_const_i64;
use super::ir::{
    CType, ClassDef, EnumDef, EnumVariant, FieldDef, MethodDef, ParamDef, StructDef, TypedefDef,
};
use super::lexer::{Token, TokenKind};

/// 针对 CTP / CTP-Mini / CTP-SOPT 头文件文法子集的纯 Rust 递归下降解析器
pub struct HeaderParser {
    tokens: Vec<Token>,
    pos: usize,
    export_macros: HashSet<String>,
    ns_stack: Vec<String>,
    pub detected_namespace: Option<String>,
    pub enums: Vec<EnumDef>,
    pub typedefs: Vec<TypedefDef>,
    pub structs: Vec<StructDef>,
    pub classes: Vec<ClassDef>,
    seen_enums: HashSet<String>,
    seen_typedefs: HashSet<String>,
    seen_structs: HashSet<String>,
    seen_classes: HashSet<String>,
}

impl HeaderParser {
    pub fn new(tokens: Vec<Token>, export_macros: HashSet<String>) -> Self {
        Self {
            tokens,
            pos: 0,
            export_macros,
            ns_stack: Vec::new(),
            detected_namespace: None,
            enums: Vec::new(),
            typedefs: Vec::new(),
            structs: Vec::new(),
            classes: Vec::new(),
            seen_enums: HashSet::new(),
            seen_typedefs: HashSet::new(),
            seen_structs: HashSet::new(),
            seen_classes: HashSet::new(),
        }
    }

    pub fn parse_all(&mut self) -> Result<(), String> {
        while !self.eof() {
            self.parse_top_level_item()?;
        }
        Ok(())
    }

    fn parse_top_level_item(&mut self) -> Result<(), String> {
        self.skip_export_attributes();
        if self.eof() {
            return Ok(());
        }

        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
            return Ok(());
        }

        if matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
            return Ok(());
        }

        let kw = match self.peek_ident() {
            Some(s) => s.to_string(),
            None => {
                let tok = self.peek().unwrap();
                return Err(format!(
                    "{}:{}: 顶层语法错误，意外 token: {:?}",
                    tok.file, tok.line, tok.kind
                ));
            }
        };

        match kw.as_str() {
            "namespace" => self.parse_namespace(),
            "enum" => self.parse_enum(),
            "typedef" => self.parse_typedef(),
            "struct" => self.parse_struct(),
            "class" => self.parse_class(),
            "extern" => self.skip_extern_block(),
            "using" => self.skip_using_decl(),
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "{}:{}: 顶层未支持的声明关键字 `{}`",
                    tok.file, tok.line, kw
                ))
            }
        }
    }

    fn parse_namespace(&mut self) -> Result<(), String> {
        self.pos += 1;
        let ns_name = self.expect_ident()?;
        self.expect_kind(TokenKind::LBrace)?;
        self.ns_stack.push(ns_name);
        if self.detected_namespace.is_none() {
            self.detected_namespace = Some(self.ns_stack.join("::"));
        }

        while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
            self.parse_top_level_item()?;
        }
        self.expect_kind(TokenKind::RBrace)?;
        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
        }
        self.ns_stack.pop();
        Ok(())
    }

    fn skip_extern_block(&mut self) -> Result<(), String> {
        self.pos += 1;
        if matches!(self.peek_kind(), Some(TokenKind::StrLit(_))) {
            self.pos += 1;
        }
        if matches!(self.peek_kind(), Some(TokenKind::LBrace)) {
            self.pos += 1;
            while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
                self.parse_top_level_item()?;
            }
            self.expect_kind(TokenKind::RBrace)?;
        }
        Ok(())
    }

    fn skip_using_decl(&mut self) -> Result<(), String> {
        // 兼容 `using namespace ctp_sopt;` 等声明
        while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
        }
        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
        }
        Ok(())
    }

    fn parse_enum(&mut self) -> Result<(), String> {
        let doc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
        self.pos += 1;
        if self.peek_ident() == Some("class") {
            self.pos += 1;
        }
        let name = self.expect_ident()?;

        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
            return Ok(());
        }

        if matches!(self.peek_kind(), Some(TokenKind::Colon)) {
            self.pos += 1;
            let _ = self.parse_base_type()?;
        }

        self.expect_kind(TokenKind::LBrace)?;
        let mut variants = Vec::new();
        let mut next_val: i64 = 0;

        while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
            let vdoc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
            let vname = self.expect_ident()?;
            let val = if matches!(self.peek_kind(), Some(TokenKind::Eq)) {
                self.pos += 1;
                let expr_str = self.collect_expr_until(&[TokenKind::Comma, TokenKind::RBrace])?;
                let v = eval_const_i64(&expr_str)?;
                next_val = v + 1;
                v
            } else {
                let v = next_val;
                next_val += 1;
                v
            };

            variants.push(EnumVariant {
                name: vname,
                value: val,
                comment: vdoc,
            });

            if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                self.pos += 1;
            }
        }

        self.expect_kind(TokenKind::RBrace)?;
        self.expect_kind(TokenKind::Semi)?;

        if self.seen_enums.insert(name.clone()) {
            self.enums.push(EnumDef {
                name,
                variants,
                comment: doc,
            });
        }
        Ok(())
    }

    fn parse_typedef(&mut self) -> Result<(), String> {
        let doc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
        self.pos += 1;

        let mut base_ty = self.parse_type_with_pointers()?;
        let alias = self.expect_ident()?;
        base_ty = self.parse_optional_array_suffix(base_ty)?;
        self.expect_kind(TokenKind::Semi)?;

        if self.seen_typedefs.insert(alias.clone()) {
            self.typedefs.push(TypedefDef {
                name: alias,
                target: base_ty,
                comment: doc,
            });
        }
        Ok(())
    }

    fn parse_struct(&mut self) -> Result<(), String> {
        let doc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
        self.pos += 1;
        self.skip_export_attributes();
        let name = self.expect_ident()?;

        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
            return Ok(());
        }

        self.expect_kind(TokenKind::LBrace)?;
        let mut fields = Vec::new();

        while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
            if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
                self.pos += 1;
                continue;
            }
            let fdoc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
            let mut ty = self.parse_type_with_pointers()?;
            let fname = self.expect_ident()?;
            ty = self.parse_optional_array_suffix(ty)?;
            self.expect_kind(TokenKind::Semi)?;

            fields.push(FieldDef {
                name: fname,
                ty,
                comment: fdoc,
            });
        }

        self.expect_kind(TokenKind::RBrace)?;
        self.expect_kind(TokenKind::Semi)?;

        if self.seen_structs.insert(name.clone()) {
            self.structs.push(StructDef {
                name,
                fields,
                comment: doc,
            });
        }
        Ok(())
    }

    fn parse_class(&mut self) -> Result<(), String> {
        let doc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
        self.pos += 1;
        self.skip_export_attributes();
        let name = self.expect_ident()?;

        if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
            self.pos += 1;
            return Ok(());
        }

        let mut base_classes = Vec::new();
        if matches!(self.peek_kind(), Some(TokenKind::Colon)) {
            self.pos += 1;
            loop {
                if matches!(
                    self.peek_ident(),
                    Some("public" | "protected" | "private" | "virtual")
                ) {
                    self.pos += 1;
                    continue;
                }
                let base_name = self.parse_qualified_ident()?;
                base_classes.push(base_name);
                if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }

        self.expect_kind(TokenKind::LBrace)?;
        let mut methods = Vec::new();
        let mut has_virtual_dtor = false;

        while !self.eof() && !matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
            if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
                self.pos += 1;
                continue;
            }

            if matches!(self.peek_ident(), Some("public" | "protected" | "private"))
                && matches!(self.peek_kind_at(1), Some(TokenKind::Colon))
            {
                self.pos += 2;
                continue;
            }

            let member_doc = self.peek().map(|t| t.doc.clone()).unwrap_or_default();
            let member_file = self.peek().map(|t| t.file.clone()).unwrap_or_default();
            let member_line = self.peek().map(|t| t.line).unwrap_or(0);

            let mut is_virtual = false;
            let mut is_static = false;

            loop {
                match self.peek_ident() {
                    Some("virtual") => {
                        is_virtual = true;
                        self.pos += 1;
                    }
                    Some("static") => {
                        is_static = true;
                        self.pos += 1;
                    }
                    Some("inline" | "explicit") => {
                        self.pos += 1;
                    }
                    _ => break,
                }
            }

            if matches!(self.peek_kind(), Some(TokenKind::Tilde)) {
                if is_virtual {
                    has_virtual_dtor = true;
                }
                self.pos += 1;
                let _ = self.expect_ident()?;
                self.expect_kind(TokenKind::LParen)?;
                self.skip_until_matching_rparen()?;
                self.skip_method_body_or_semi()?;
                continue;
            }

            if self.peek_ident() == Some(name.as_str())
                && matches!(self.peek_kind_at(1), Some(TokenKind::LParen))
            {
                self.pos += 2;
                self.skip_until_matching_rparen()?;
                self.skip_method_body_or_semi()?;
                continue;
            }

            let return_type = self.parse_type_with_pointers()?;
            let method_name = self.expect_ident()?;
            self.expect_kind(TokenKind::LParen)?;
            let params = self.parse_param_list()?;
            self.expect_kind(TokenKind::RParen)?;

            let mut is_const = false;
            if self.peek_ident() == Some("const") {
                is_const = true;
                self.pos += 1;
            }
            while matches!(self.peek_ident(), Some("override" | "final" | "noexcept")) {
                self.pos += 1;
            }

            let is_pure_virtual = self.skip_method_body_or_semi()?;

            methods.push(MethodDef {
                name: method_name,
                return_type,
                params,
                is_virtual,
                is_pure_virtual,
                is_static,
                is_const,
                comment: member_doc,
                file: member_file,
                line: member_line,
            });
        }

        self.expect_kind(TokenKind::RBrace)?;
        self.expect_kind(TokenKind::Semi)?;

        let namespace = if self.ns_stack.is_empty() {
            None
        } else {
            Some(self.ns_stack.join("::"))
        };

        if self.seen_classes.insert(name.clone()) {
            self.classes.push(ClassDef {
                name,
                namespace,
                base_classes,
                methods,
                has_virtual_dtor,
                comment: doc,
            });
        }
        Ok(())
    }

    fn parse_param_list(&mut self) -> Result<Vec<ParamDef>, String> {
        let mut params = Vec::new();
        if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
            return Ok(params);
        }
        if self.peek_ident() == Some("void")
            && matches!(self.peek_kind_at(1), Some(TokenKind::RParen))
        {
            self.pos += 1;
            return Ok(params);
        }

        loop {
            let (ty, is_top_const) = self.parse_type_with_pointers_and_const()?;

            let name = if matches!(self.peek_kind(), Some(TokenKind::Ident(_))) {
                self.expect_ident()?
            } else {
                format!("arg{}", params.len())
            };

            let ty = self.parse_optional_array_suffix(ty)?;

            let default_value = if matches!(self.peek_kind(), Some(TokenKind::Eq)) {
                self.pos += 1;
                Some(self.collect_expr_until(&[TokenKind::Comma, TokenKind::RParen])?)
            } else {
                None
            };

            params.push(ParamDef {
                name,
                ty,
                is_top_const,
                default_value,
            });

            if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                self.pos += 1;
            } else {
                break;
            }
        }

        Ok(params)
    }

    fn parse_type_with_pointers(&mut self) -> Result<CType, String> {
        let (ty, _) = self.parse_type_with_pointers_and_const()?;
        Ok(ty)
    }

    fn parse_type_with_pointers_and_const(&mut self) -> Result<(CType, bool), String> {
        let mut leading_const = false;
        while matches!(self.peek_ident(), Some("const" | "volatile")) {
            if self.peek_ident() == Some("const") {
                leading_const = true;
            }
            self.pos += 1;
        }

        let base = self.parse_base_type()?;

        while matches!(self.peek_ident(), Some("const" | "volatile")) {
            if self.peek_ident() == Some("const") {
                leading_const = true;
            }
            self.pos += 1;
        }

        let mut ty = base;
        let mut ptr_count = 0usize;
        let mut current_pointee_const = leading_const;

        while matches!(self.peek_kind(), Some(TokenKind::Star)) {
            self.pos += 1;
            ty = CType::Pointer {
                inner: Box::new(ty),
                is_const: current_pointee_const,
            };
            ptr_count += 1;
            current_pointee_const = false;
            while matches!(self.peek_ident(), Some("const" | "volatile")) {
                if self.peek_ident() == Some("const") {
                    current_pointee_const = true;
                }
                self.pos += 1;
            }
        }

        let is_top_const = if ptr_count == 0 {
            leading_const
        } else {
            current_pointee_const
        };

        Ok((ty, is_top_const))
    }

    fn parse_base_type(&mut self) -> Result<CType, String> {
        if matches!(self.peek_ident(), Some("struct" | "enum" | "class")) {
            self.pos += 1;
        }

        let first = self
            .peek_ident()
            .ok_or_else(|| format!("期望类型名，但遇到 {:?}", self.peek()))?;

        match first {
            "void" => {
                self.pos += 1;
                Ok(CType::Void)
            }
            "bool" => {
                self.pos += 1;
                Ok(CType::Bool)
            }
            "float" => {
                self.pos += 1;
                Ok(CType::Float)
            }
            "double" => {
                self.pos += 1;
                Ok(CType::Double)
            }
            "char" => {
                self.pos += 1;
                Ok(CType::Char)
            }
            "signed" => {
                self.pos += 1;
                match self.peek_ident() {
                    Some("char") => {
                        self.pos += 1;
                        Ok(CType::SChar)
                    }
                    Some("short") => {
                        self.pos += 1;
                        self.consume_optional_int();
                        Ok(CType::Short)
                    }
                    Some("int") => {
                        self.pos += 1;
                        Ok(CType::Int)
                    }
                    Some("long") => self.parse_long_family(false),
                    _ => Ok(CType::Int),
                }
            }
            "unsigned" => {
                self.pos += 1;
                match self.peek_ident() {
                    Some("char") => {
                        self.pos += 1;
                        Ok(CType::UChar)
                    }
                    Some("short") => {
                        self.pos += 1;
                        self.consume_optional_int();
                        Ok(CType::UShort)
                    }
                    Some("int") => {
                        self.pos += 1;
                        Ok(CType::UInt)
                    }
                    Some("long") => self.parse_long_family(true),
                    _ => Ok(CType::UInt),
                }
            }
            "short" => {
                self.pos += 1;
                self.consume_optional_int();
                Ok(CType::Short)
            }
            "int" => {
                self.pos += 1;
                Ok(CType::Int)
            }
            "long" => self.parse_long_family(false),
            _ => {
                let qname = self.parse_qualified_ident()?;
                Ok(CType::Named(qname))
            }
        }
    }

    fn parse_long_family(&mut self, unsigned: bool) -> Result<CType, String> {
        self.pos += 1;
        if self.peek_ident() == Some("long") {
            self.pos += 1;
            self.consume_optional_int();
            Ok(if unsigned {
                CType::ULongLong
            } else {
                CType::LongLong
            })
        } else if self.peek_ident() == Some("double") {
            self.pos += 1;
            Ok(CType::Double)
        } else {
            self.consume_optional_int();
            Ok(if unsigned { CType::ULong } else { CType::Long })
        }
    }

    fn consume_optional_int(&mut self) {
        if self.peek_ident() == Some("int") {
            self.pos += 1;
        }
    }

    fn parse_optional_array_suffix(&mut self, mut ty: CType) -> Result<CType, String> {
        while matches!(self.peek_kind(), Some(TokenKind::LBracket)) {
            self.pos += 1;
            if matches!(self.peek_kind(), Some(TokenKind::RBracket)) {
                self.pos += 1;
                ty = CType::Array {
                    inner: Box::new(ty),
                    len: None,
                };
            } else {
                let expr_str = self.collect_expr_until(&[TokenKind::RBracket])?;
                self.expect_kind(TokenKind::RBracket)?;
                let val = eval_const_i64(&expr_str)?;
                if val < 0 {
                    return Err(format!("数组长度不能为负数: {}", val));
                }
                ty = CType::Array {
                    inner: Box::new(ty),
                    len: Some(val as usize),
                };
            }
        }
        Ok(ty)
    }

    fn parse_qualified_ident(&mut self) -> Result<String, String> {
        let mut out = String::new();
        if matches!(self.peek_kind(), Some(TokenKind::ColonColon)) {
            self.pos += 1;
        }
        out.push_str(&self.expect_ident()?);
        while matches!(self.peek_kind(), Some(TokenKind::ColonColon)) {
            self.pos += 1;
            out.push_str("::");
            out.push_str(&self.expect_ident()?);
        }
        Ok(out)
    }

    fn skip_export_attributes(&mut self) {
        loop {
            match self.peek_ident() {
                Some("__declspec") | Some("__attribute__") => {
                    self.pos += 1;
                    if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                        self.pos += 1;
                        let _ = self.skip_until_matching_rparen();
                    }
                }
                Some(id) if self.export_macros.contains(id) => {
                    self.pos += 1;
                }
                _ => break,
            }
        }
    }

    fn skip_method_body_or_semi(&mut self) -> Result<bool, String> {
        let mut is_pure = false;
        if matches!(self.peek_kind(), Some(TokenKind::Eq)) {
            self.pos += 1;
            if let Some(TokenKind::IntLit(v)) = self.peek_kind() {
                if v == "0" {
                    is_pure = true;
                }
            }
            self.pos += 1;
            self.expect_kind(TokenKind::Semi)?;
            return Ok(is_pure);
        }

        if matches!(self.peek_kind(), Some(TokenKind::LBrace)) {
            self.pos += 1;
            let mut depth = 1usize;
            while !self.eof() && depth > 0 {
                match self.peek_kind() {
                    Some(TokenKind::LBrace) => depth += 1,
                    Some(TokenKind::RBrace) => depth -= 1,
                    _ => {}
                }
                self.pos += 1;
            }
            if matches!(self.peek_kind(), Some(TokenKind::Semi)) {
                self.pos += 1;
            }
            return Ok(false);
        }

        self.expect_kind(TokenKind::Semi)?;
        Ok(false)
    }

    fn skip_until_matching_rparen(&mut self) -> Result<(), String> {
        let mut depth = 1usize;
        while !self.eof() && depth > 0 {
            match self.peek_kind() {
                Some(TokenKind::LParen) => depth += 1,
                Some(TokenKind::RParen) => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn collect_expr_until(&mut self, stops: &[TokenKind]) -> Result<String, String> {
        let mut parts = Vec::new();
        let mut paren_depth = 0usize;
        while !self.eof() {
            if paren_depth == 0 {
                if let Some(k) = self.peek_kind() {
                    if stops.contains(k) {
                        break;
                    }
                }
            }
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            match &tok.kind {
                TokenKind::LParen => {
                    paren_depth += 1;
                    parts.push("(".to_string());
                }
                TokenKind::RParen => {
                    paren_depth = paren_depth.saturating_sub(1);
                    parts.push(")".to_string());
                }
                TokenKind::Ident(s)
                | TokenKind::IntLit(s)
                | TokenKind::StrLit(s)
                | TokenKind::CharLit(s) => parts.push(s.clone()),
                TokenKind::Plus => parts.push("+".to_string()),
                TokenKind::Minus => parts.push("-".to_string()),
                TokenKind::Star => parts.push("*".to_string()),
                TokenKind::Slash => parts.push("/".to_string()),
                TokenKind::Percent => parts.push("%".to_string()),
                TokenKind::Pipe => parts.push("|".to_string()),
                TokenKind::Amp => parts.push("&".to_string()),
                TokenKind::Lt => parts.push("<".to_string()),
                TokenKind::Gt => parts.push(">".to_string()),
                TokenKind::ColonColon => parts.push("::".to_string()),
                other => {
                    return Err(format!(
                        "{}:{}: 表达式中出现未预期 token: {:?}",
                        tok.file, tok.line, other
                    ));
                }
            }
        }
        Ok(parts.join(" "))
    }

    fn eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.tokens.get(self.pos).map(|t| &t.kind)
    }

    fn peek_kind_at(&self, offset: usize) -> Option<&TokenKind> {
        self.tokens.get(self.pos + offset).map(|t| &t.kind)
    }

    fn peek_ident(&self) -> Option<&str> {
        match self.peek_kind() {
            Some(TokenKind::Ident(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.tokens.get(self.pos) {
            Some(Token {
                kind: TokenKind::Ident(s),
                ..
            }) => {
                let s = s.clone();
                self.pos += 1;
                Ok(s)
            }
            other => Err(format!("期望标识符，实际遇到 {:?}", other)),
        }
    }

    fn expect_kind(&mut self, expected: TokenKind) -> Result<(), String> {
        match self.tokens.get(self.pos) {
            Some(tok) if tok.kind == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(tok) => Err(format!(
                "{}:{}: 期望 {:?}，实际遇到 {:?}",
                tok.file, tok.line, expected, tok.kind
            )),
            None => Err(format!("文件提前结束，期望 {:?}", expected)),
        }
    }
}
