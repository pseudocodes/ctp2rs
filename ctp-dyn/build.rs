#![allow(unreachable_code)]
#[cfg(all(feature = "v1alpha1", feature = "v1alpha2"))]
compile_error!("features `v1alpha1` and `v1alpha2` cannot be enabled at the same time");

#[cfg(not(any(feature = "v1alpha1", feature = "v1alpha2")))]
compile_error!("one API layer feature must be enabled: `v1alpha1` or `v1alpha2`");

use std::env;
use std::env::var;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

mod codegen;
use codegen::*;

macro_rules! p {
    ($($tokens: tt)*) => {
        println!("cargo::warning={}", format!($($tokens)*))
    }
}
fn get_sdk_path() -> &'static std::path::Path {
    // Feature 互斥检查：同一时间只能启用一个 CTP 版本
    let version_features: &[(&str, bool)] = &[
        ("ctp_v6_7_2", cfg!(feature = "ctp_v6_7_2")),
        ("ctp_v6_7_7", cfg!(feature = "ctp_v6_7_7")),
        // Cargo 默认启用 6.7.13，显式选择 6.7.16 时由新版覆盖。
        (
            "ctp_v6_7_13",
            cfg!(all(feature = "ctp_v6_7_13", not(feature = "ctp_v6_7_16"))),
        ),
        ("ctp_v6_7_16", cfg!(feature = "ctp_v6_7_16")),
        ("mini_v1_7_0", cfg!(feature = "mini_v1_7_0")),
        ("mini_v1_7_5", cfg!(feature = "mini_v1_7_5")),
        ("sopt_v3_7_3", cfg!(feature = "sopt_v3_7_3")),
        ("sopt_v3_7_5", cfg!(feature = "sopt_v3_7_5")),
    ];
    let enabled: Vec<&str> = version_features
        .iter()
        .filter(|(_, enabled)| *enabled)
        .map(|(name, _)| *name)
        .collect();
    if enabled.len() > 1 {
        p!(
            "WARNING: Multiple CTP version features enabled simultaneously: [{}]. \
             This may be caused by Cargo workspace feature unification. \
             The first matched version will be used. \
             For correct behavior, build specific packages with `cargo build -p <package>`.",
            enabled.join(", ")
        );
    }

    // 基于版本的分支判断
    if cfg!(feature = "mini_v1_7_0") {
        if cfg!(target_os = "linux") {
            return Path::new("./api/mini/v1.7.0/CTPIIMini_V1.7.0_linux64_api_20240923/");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/mini/v1.7.0/CTPIIMini_V1.7.0_win_api_20240923/win64/");
        }
    }

    if cfg!(feature = "mini_v1_7_5") {
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            return Path::new("./api/mini/v1.7.5/CTPMini_V1.7.5_linux64_api_20260115/");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/mini/v1.7.5/CTPMini_V1.7.5_win_api_20260115/win64/");
        }
    }

    if cfg!(feature = "sopt_v3_7_3") {
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            return Path::new("./api/ctpsopt/v3.7.3/v3.7.3_20240910_api_traderapi_linux64_se/");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/ctpsopt/v3.7.3/20240910_traderapi64_windows_se/");
        }
    }

    if cfg!(feature = "sopt_v3_7_5") {
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            return Path::new("./api/ctpsopt/v3.7.5/v3.7.5_20251125_api_traderapi_linux64_se/");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/ctpsopt/v3.7.5/20251125_traderapi64_windows_se/");
        }
    }

    // ── CTP 主线版本（按优先级排列，非 default 版本优先）──
    // 当 workspace feature unification 导致多个版本同时启用时，
    // 非 default 版本（由 example 显式指定）应优先于 default 版本。
    // 当前 default = ctp_v6_7_13，因此放在最后匹配。

    if cfg!(feature = "ctp_v6_7_2") {
        if cfg!(target_os = "windows") {
            return Path::new("./api/ctp/v6.7.2/v6.7.2_20230913_api_traderapi64_se_windows");
        }
        if cfg!(feature = "openctp") {
            return Path::new("./api/ctp/v6.7.2/v6.7.2_20230913_api_traderapi_se_linux64");
        }
        if cfg!(target_os = "macos") {
            return Path::new("./api/ctp/v6.7.2/v6.7.2_MacOS_20231016");
        }
        if cfg!(target_os = "linux") {
            return Path::new("./api/ctp/v6.7.2/v6.7.2_20230913_api_traderapi_se_linux64");
        }
    }

    if cfg!(feature = "ctp_v6_7_7") {
        if cfg!(target_os = "macos") {
            if cfg!(feature = "openctp") {
                return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_api_traderapi_se_linux64");
            }
            return Path::new("./api/ctp/v6.7.7/v6.7.7_MacOS_20240716");
        }
        if cfg!(target_os = "linux") {
            return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_api_traderapi_se_linux64");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_traderapi64_se_windows/");
        }
    }

    if cfg!(feature = "ctp_v6_7_16") {
        let os = var("CARGO_CFG_TARGET_OS").unwrap();
        let arch = var("CARGO_CFG_TARGET_ARCH").unwrap();
        return match (os.as_str(), arch.as_str()) {
            ("linux", "x86_64") => {
                Path::new("./api/ctp/v6.7.16/v6.7.16_20261103_api_traderapi_se_linux64")
            }
            ("windows", "x86_64") => Path::new("./api/ctp/v6.7.16/v6.7.16_20261103_winApi"),
            _ => panic!(
                "ctp_v6_7_16 only supports Windows and Linux x86_64, got {os}/{arch}. \
                 For macOS use ctp_v6_7_13."
            ),
        };
    }

    // default 版本（ctp_v6_7_13）放最后，仅在没有其他显式版本匹配时生效
    if cfg!(feature = "ctp_v6_7_13") {
        if cfg!(target_os = "macos") {
            return Path::new("./api/ctp/v6.7.13/v6.7.13_MacOS_20260529");
        }
        if cfg!(target_os = "linux") {
            return Path::new("./api/ctp/v6.7.13/v6.7.13_20260225_api_traderapi_se_linux64");
        }
        if cfg!(target_os = "windows") {
            return Path::new("./api/ctp/v6.7.13/v6.7.13_20260225_winApi");
        }
    }

    // 没有任何版本 feature 启用时（default-features = false 且未选版本），
    // fallback 到 v6.7.7：其 create 接口为非 union 签名，与 builder.rs 默认符号兼容
    if cfg!(target_os = "macos") {
        if cfg!(feature = "openctp") {
            return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_api_traderapi_se_linux64");
        }
        return Path::new("./api/ctp/v6.7.7/v6.7.7_MacOS_20240716");
    }
    if cfg!(target_os = "linux") {
        return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_api_traderapi_se_linux64");
    }
    if cfg!(target_os = "windows") {
        return Path::new("./api/ctp/v6.7.7/v6.7.7_20240607_traderapi64_se_windows/");
    }

    panic!("Unsupported target platform.");
}

fn ensure_dir_exists(path: &PathBuf) -> io::Result<()> {
    if !path.exists() {
        // 如果目录不存在，创建它（包括父目录）
        fs::create_dir_all(path)?;
    }
    Ok(())
}

fn build_dyn() {
    #[cfg(feature = "v1alpha1")]
    let version = "v1alpha1";

    #[cfg(feature = "v1alpha2")]
    let version: &str = "v1alpha2";

    let base_dir = var("CARGO_MANIFEST_DIR").unwrap();
    let source_dir = Path::new(&base_dir).join("src");
    let generate_dir = source_dir.join(version);
    let _ = ensure_dir_exists(&generate_dir);

    println!("cargo:rerun-if-env-changed=CTP_API_INCLUDE_DIR");
    let sdk_path = if env::var("CTP_API_INCLUDE_DIR").is_ok() {
        get_ctp_include_path().unwrap_or_else(|e| {
            p!(
                "fetch `CTP_API_INCLUDE_DIR` environment variable failed {}. Using default path.",
                e
            );
            get_sdk_path().to_path_buf()
        })
    } else {
        get_sdk_path().to_path_buf()
    };
    p!("sdk_path: {}", sdk_path.display());

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=codegen");

    let ir = parse_sdk_dir(&sdk_path).expect("纯 Rust 解析 CTP SDK 头文件失败");

    let out_path = PathBuf::from(var("OUT_DIR").unwrap());
    let mod_rs_path = Path::new(&out_path).join("mod.rs");
    if !mod_rs_path.exists() {
        fs::write(
            mod_rs_path,
            "// This file is generated by build.rs. Do not edit.\n",
        )
        .unwrap();
    }
    generate_mduser_wrapper_code(&ir, &out_path, &CodegenConfig::default());
    generate_trader_wrapper_code(&ir, &out_path, &CodegenConfig::default());

    if let Err(_err) = generate_errors_wrapper_code(sdk_path.join("error.xml"), &out_path) {
        // panic!("Failed to generate errors wrapper code: {}", err);
    }

    let bindings_code = generate_bindings_code(&ir);
    let binding_file = out_path.join("bindings.rs");
    fs::write(&binding_file, bindings_code).expect("Couldn't write bindings!");
}

fn main() {
    build_dyn();
}
