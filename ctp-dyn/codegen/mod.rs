pub mod bindings;
pub mod cpp_parser;
pub mod encoding;
pub mod errors;
pub mod expr;
pub mod generator;
pub mod ir;
pub mod lexer;
pub mod naming;
pub mod parser;
pub mod preproc;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub use bindings::generate_bindings_code;
pub use errors::generate_errors_wrapper_code;
pub use ir::SdkIr;
use parser::ApiKind;
pub use parser::CodegenConfig;

/// 纯 Rust 解析 CTP SDK 头文件目录（零 libclang / bindgen 依赖）
pub fn parse_sdk_dir<P: AsRef<Path>>(sdk_dir: P) -> Result<SdkIr, String> {
    let dir = sdk_dir.as_ref();
    if !dir.exists() {
        return Err(format!("SDK 头文件目录不存在: {}", dir.display()));
    }

    let md_path = dir.join("ThostFtdcMdApi.h");
    let trader_path = dir.join("ThostFtdcTraderApi.h");

    let mut pp = preproc::Preprocessor::new(dir.to_path_buf());
    if md_path.exists() {
        pp.process_file(&md_path)?;
    }
    if trader_path.exists() {
        pp.process_file(&trader_path)?;
    }
    let pre = pp.finish();

    let mut all_tokens = Vec::new();
    for chunk in &pre.chunks {
        let mut toks = lexer::tokenize(&chunk.file, &chunk.text)?;
        all_tokens.append(&mut toks);
    }

    let mut hp = cpp_parser::HeaderParser::new(all_tokens, pre.export_macros);
    hp.parse_all()?;

    Ok(SdkIr {
        namespace: hp.detected_namespace,
        constants: pre.constants,
        enums: hp.enums,
        typedefs: hp.typedefs,
        structs: hp.structs,
        classes: hp.classes,
    })
}

/// 生成 Trader API/SPI 文件
pub fn generate_trader_wrapper_code<P: AsRef<Path>>(
    ir: &SdkIr,
    out_dir: P,
    config: &CodegenConfig,
) {
    let kind = ApiKind::Trader;

    let api_methods = parser::extract_methods(ir, kind.api_class(), config);
    let spi_methods = parser::extract_methods(ir, kind.spi_class(), config);

    let api_code = generator::generate_api_file(kind, &api_methods, config);
    let spi_code = generator::generate_spi_file(kind, &spi_methods, config);

    fs::write(out_dir.as_ref().join("traderapi.rs"), api_code).expect("写入 traderapi.rs 失败");
    fs::write(out_dir.as_ref().join("traderspi.rs"), spi_code).expect("写入 traderspi.rs 失败");
}

/// 生成 MdUser API/SPI 文件
pub fn generate_mduser_wrapper_code<P: AsRef<Path>>(
    ir: &SdkIr,
    out_dir: P,
    config: &CodegenConfig,
) {
    let kind = ApiKind::Md;

    let api_methods = parser::extract_methods(ir, kind.api_class(), config);
    let spi_methods = parser::extract_methods(ir, kind.spi_class(), config);

    let api_code = generator::generate_api_file(kind, &api_methods, config);
    let spi_code = generator::generate_spi_file(kind, &spi_methods, config);

    fs::write(out_dir.as_ref().join("mdapi.rs"), api_code).expect("写入 mdapi.rs 失败");
    fs::write(out_dir.as_ref().join("mdspi.rs"), spi_code).expect("写入 mdspi.rs 失败");
}

pub fn get_ctp_include_path() -> Result<PathBuf, String> {
    let path_str = env::var("CTP_API_INCLUDE_DIR")
        .map_err(|_| "Environment variable `CTP_API_INCLUDE_DIR` not found".to_string())?;

    if path_str.trim().is_empty() {
        return Err("Path cannot be empty".to_string());
    }

    let path = Path::new(&path_str);

    let absolute_path = env::current_dir()
        .map_err(|_| "Failed to get current directory".to_string())?
        .join(if path.is_absolute() {
            path
        } else {
            Path::new(&path_str)
        });

    let canonical_path = absolute_path
        .canonicalize()
        .map_err(|_| format!("Path does not exist: {}", absolute_path.display()))?;

    if !canonical_path.exists() {
        return Err(format!("Path does not exist: {}", canonical_path.display()));
    }

    Ok(canonical_path)
}
