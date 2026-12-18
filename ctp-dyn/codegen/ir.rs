#![allow(dead_code)]

use std::collections::HashMap;

/// 从 CTP SDK 头文件目录解析出的统一语义 IR（纯 Rust，零 libclang）
#[derive(Debug, Clone, Default)]
pub struct SdkIr {
    pub namespace: Option<String>,
    pub constants: Vec<ConstDef>,
    pub enums: Vec<EnumDef>,
    pub typedefs: Vec<TypedefDef>,
    pub structs: Vec<StructDef>,
    pub classes: Vec<ClassDef>,
}

impl SdkIr {
    pub fn find_class(&self, name: &str) -> Option<&ClassDef> {
        self.classes.iter().find(|c| c.name == name)
    }

    pub fn typedef_map(&self) -> HashMap<&str, &CType> {
        self.typedefs
            .iter()
            .map(|t| (t.name.as_str(), &t.target))
            .collect()
    }

    pub fn is_enum(&self, name: &str) -> bool {
        let short = strip_namespace(name);
        self.enums.iter().any(|e| e.name == short)
    }

    pub fn resolve_canonical<'a>(&'a self, ty: &'a CType, map: &HashMap<&str, &'a CType>) -> CType {
        resolve_with_map(ty, map, 0)
    }
}

fn resolve_with_map(ty: &CType, map: &HashMap<&str, &CType>, depth: usize) -> CType {
    if depth > 16 {
        return ty.clone();
    }
    match ty {
        CType::Named(name) => {
            let short = strip_namespace(name);
            if let Some(target) = map.get(short) {
                resolve_with_map(target, map, depth + 1)
            } else {
                CType::Named(short.to_string())
            }
        }
        CType::Pointer { inner, is_const } => CType::Pointer {
            inner: Box::new(resolve_with_map(inner, map, depth + 1)),
            is_const: *is_const,
        },
        CType::Array { inner, len } => CType::Array {
            inner: Box::new(resolve_with_map(inner, map, depth + 1)),
            len: *len,
        },
        other => other.clone(),
    }
}

pub fn strip_namespace(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstDef {
    pub name: String,
    pub value: ConstValue,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstValue {
    Char(u8),
    Int(i64),
    Str(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<EnumVariant>,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    pub name: String,
    pub value: i64,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedefDef {
    pub name: String,
    pub target: CType,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<FieldDef>,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDef {
    pub name: String,
    pub ty: CType,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    pub namespace: Option<String>,
    pub base_classes: Vec<String>,
    pub methods: Vec<MethodDef>,
    pub has_virtual_dtor: bool,
    pub comment: String,
}

impl ClassDef {
    pub fn virtual_methods(&self) -> impl Iterator<Item = &MethodDef> {
        self.methods.iter().filter(|m| m.is_virtual && !m.is_static)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDef {
    pub name: String,
    pub return_type: CType,
    pub params: Vec<ParamDef>,
    pub is_virtual: bool,
    pub is_pure_virtual: bool,
    pub is_static: bool,
    pub is_const: bool,
    pub comment: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDef {
    pub name: String,
    pub ty: CType,
    pub is_top_const: bool,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CType {
    Void,
    Bool,
    Char,
    SChar,
    UChar,
    Short,
    UShort,
    Int,
    UInt,
    Long,
    ULong,
    LongLong,
    ULongLong,
    Float,
    Double,
    Named(String),
    Pointer {
        inner: Box<CType>,
        is_const: bool,
    },
    Array {
        inner: Box<CType>,
        len: Option<usize>,
    },
}
