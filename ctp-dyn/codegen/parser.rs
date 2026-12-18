// ─── IR 适配层（纯 Rust SdkIr → MethodInfo）───────────────────
//
// 所有从纯 Rust 头文件解析器提取的 AST 信息都转换为以下数据结构，
// generator.rs 只消费这些结构，零 libclang 依赖。

use std::collections::HashMap;

use inflector::Inflector;

use super::ir::{strip_namespace, CType, MethodDef, ParamDef, SdkIr};

/// 结构体指针在生成代码中的表示风格
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)]
pub enum PointerStyle {
    /// `*const T` / `*mut T` — 原始指针
    RawConst,
    RawMut,
    /// `&mut T` — 可变引用（API 端默认）
    MutRef,
    /// `&T` — 不可变引用
    Ref,
    /// `Option<&T>` — 可选引用（SPI trait 端默认）
    OptionRef,
}

/// codegen 配置，控制代码生成行为
#[derive(Clone, Debug)]
pub struct CodegenConfig {
    /// 方法名是否转为 snake_case（true: req_user_login, false: ReqUserLogin）
    pub method_to_snake: bool,
    /// 参数名是否转为 snake_case（true: p_rsp_info, false: pRspInfo）
    pub param_to_snake: bool,
    /// API 端结构体指针参数的风格（默认 MutRef → `&mut T`）
    pub api_pointer_style: PointerStyle,
    /// SPI trait 端结构体指针参数的风格（默认 OptionRef → `Option<&T>`）
    pub spi_pointer_style: PointerStyle,
}

impl Default for CodegenConfig {
    fn default() -> Self {
        Self {
            method_to_snake: true,
            param_to_snake: true,
            api_pointer_style: PointerStyle::MutRef,
            spi_pointer_style: PointerStyle::OptionRef,
        }
    }
}

/// API 类型：行情 or 交易
#[derive(Clone, Copy, Debug)]
pub enum ApiKind {
    Md,
    Trader,
}

impl ApiKind {
    pub fn api_class(&self) -> &'static str {
        match self {
            ApiKind::Md => "CThostFtdcMdApi",
            ApiKind::Trader => "CThostFtdcTraderApi",
        }
    }
    pub fn spi_class(&self) -> &'static str {
        match self {
            ApiKind::Md => "CThostFtdcMdSpi",
            ApiKind::Trader => "CThostFtdcTraderSpi",
        }
    }
    pub fn api_name(&self) -> &'static str {
        match self {
            ApiKind::Md => "MdApi",
            ApiKind::Trader => "TraderApi",
        }
    }
    pub fn spi_name(&self) -> &'static str {
        match self {
            ApiKind::Md => "MdSpi",
            ApiKind::Trader => "TraderSpi",
        }
    }
    pub fn spi_mod(&self) -> &'static str {
        match self {
            ApiKind::Md => "mdspi",
            ApiKind::Trader => "traderspi",
        }
    }
}

/// 从纯 Rust AST 提取的单个方法信息
#[derive(Clone, Debug)]
pub struct MethodInfo {
    pub cpp_name: String,
    pub rust_name: String,
    pub comment: String,
    pub params: Vec<ParamInfo>,
    pub return_type: ReturnType,
    pub is_static: bool,
    pub method_kind: MethodKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MethodKind {
    General,
    RegisterSpi,
    Release,
    RegisterString,
    Subscribe,
    Static,
}

#[derive(Clone, Debug)]
pub struct ParamInfo {
    #[allow(dead_code)]
    pub cpp_name: String,
    pub rust_name: String,
    pub kind: ParamKind,
}

#[derive(Clone, Debug)]
pub enum ParamKind {
    Int,
    Bool,
    Enum(String),
    CharPtr,
    StructPtr(String),
    IncompleteArray,
    ConstantArray(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReturnType {
    Void,
    Int,
    CharPtr,
}

/// 从纯 Rust `SdkIr` 中提取指定 C++ 类的所有非静态虚方法信息（按声明顺序）
pub fn extract_methods(ir: &SdkIr, class_name: &str, config: &CodegenConfig) -> Vec<MethodInfo> {
    let Some(cls) = ir.find_class(class_name) else {
        return Vec::new();
    };
    let td_map = ir.typedef_map();
    cls.virtual_methods()
        .map(|m| convert_method(ir, m, &td_map, config))
        .collect()
}

fn convert_method(
    ir: &SdkIr,
    m: &MethodDef,
    td_map: &HashMap<&str, &CType>,
    config: &CodegenConfig,
) -> MethodInfo {
    let cpp_name = m.name.clone();
    let rust_name = to_rust_method_name(&cpp_name, config.method_to_snake);
    let comment = format_doc_comment(&m.comment);
    let params: Vec<ParamInfo> = m
        .params
        .iter()
        .map(|p| convert_param(ir, p, td_map, config))
        .collect();
    let return_type = classify_return_type(&m.return_type);
    let method_kind = classify_method_kind(&cpp_name, m.is_static, &params);

    MethodInfo {
        cpp_name,
        rust_name,
        comment,
        params,
        return_type,
        is_static: m.is_static,
        method_kind,
    }
}

fn convert_param(
    ir: &SdkIr,
    p: &ParamDef,
    td_map: &HashMap<&str, &CType>,
    config: &CodegenConfig,
) -> ParamInfo {
    let cpp_name = p.name.clone();
    let rust_name = to_rust_param_name(&cpp_name, config.param_to_snake);
    let kind = classify_param_type(ir, &p.ty, td_map);
    ParamInfo {
        cpp_name,
        rust_name,
        kind,
    }
}

fn classify_param_type(ir: &SdkIr, ty: &CType, td_map: &HashMap<&str, &CType>) -> ParamKind {
    match ty {
        CType::Int | CType::UInt | CType::Short => ParamKind::Int,
        CType::Bool => ParamKind::Bool,
        CType::Array { len: None, .. } => ParamKind::IncompleteArray,
        CType::Pointer { inner, .. } => classify_pointee(inner),
        CType::Named(name) => {
            let short = strip_namespace(name);
            if ir.is_enum(short) {
                return ParamKind::Enum(short.to_string());
            }
            match ir.resolve_canonical(ty, td_map) {
                CType::Int | CType::UInt | CType::Short => ParamKind::Int,
                CType::Bool => ParamKind::Bool,
                CType::Array { .. } => ParamKind::ConstantArray(short.to_string()),
                CType::Pointer { inner, .. } => classify_pointee(&inner),
                _ => ParamKind::StructPtr(short.to_string()),
            }
        }
        other => panic!("未处理的参数类型: {:?}", other),
    }
}

fn classify_pointee(pointee: &CType) -> ParamKind {
    match pointee {
        CType::Char | CType::SChar | CType::UChar => ParamKind::CharPtr,
        CType::Named(n) => ParamKind::StructPtr(strip_namespace(n).to_string()),
        CType::Pointer { inner, .. } => classify_pointee(inner),
        other => panic!("未处理的指针目标类型: {:?}", other),
    }
}

fn classify_return_type(rt: &CType) -> ReturnType {
    match rt {
        CType::Void => ReturnType::Void,
        CType::Int => ReturnType::Int,
        CType::Pointer { inner, .. }
            if matches!(inner.as_ref(), CType::Char | CType::SChar | CType::UChar) =>
        {
            ReturnType::CharPtr
        }
        other => panic!("未处理的返回类型: {:?}", other),
    }
}

fn classify_method_kind(cpp_name: &str, is_static: bool, params: &[ParamInfo]) -> MethodKind {
    if is_static {
        return MethodKind::Static;
    }
    match cpp_name {
        "RegisterSpi" => MethodKind::RegisterSpi,
        "Release" => MethodKind::Release,
        "RegisterFront" | "RegisterNameServer" => MethodKind::RegisterString,
        name if name.contains("Subscribe") => {
            if params
                .iter()
                .any(|p| matches!(p.kind, ParamKind::IncompleteArray))
            {
                MethodKind::Subscribe
            } else {
                MethodKind::General
            }
        }
        _ => MethodKind::General,
    }
}

fn format_doc_comment(comment: &str) -> String {
    if comment.trim().is_empty() {
        return String::new();
    }
    comment
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| format!("/// {}", l))
        .collect::<Vec<_>>()
        .join("\n    ")
}

pub fn to_rust_method_name(cpp_name: &str, snake_case: bool) -> String {
    if snake_case {
        cpp_name.replace("UnSub", "Unsub").to_snake_case()
    } else {
        cpp_name.to_string()
    }
}

pub fn to_rust_param_name(cpp_name: &str, snake_case: bool) -> String {
    if snake_case {
        cpp_name.to_snake_case()
    } else {
        cpp_name.to_string()
    }
}
