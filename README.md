[![GitHub Site]][github] [![Crates.io Version]][crates.io] [![Rust DOC]][rust doc link]

[Crates.io Version]: https://img.shields.io/crates/v/ctp2rs
[crates.io]: https://crates.io/crates/ctp2rs
[Github Site]: https://img.shields.io/badge/Github-pseudocodes/ctp2rs-green&logo=github
[github]: https://github.com/pseudocodes/ctp2rs
[Rust Doc]: https://img.shields.io/docsrs/ctp2rs/latest
[rust doc link]: https://docs.rs/ctp2rs

# Ctp2rs
上海期货信息技术公司 CTP、CTP-Mini 和 CTP-Sopt 接口的 Rust 原生封装。

**0.2.0** 使用纯 Rust 代码生成器，构建时无需额外安装 LLVM 或 `libclang`。从 `0.1.x` 升级前请查看[变更日志](./ctp-dyn/CHANGELOG.md)。


## Features
* 支持 Windows、Linux 和 macOS，具体平台取决于所选 CTP、CTP-Mini、CTP-Sopt 或兼容动态库
* 采用 libloading 加载动态库，通过程序配置可以轻松切换不同柜台环境
* 编译指令自动切换 ctp 版本
* 保持与原生 ctp 接口一致的调用方式，更方便跨语言的项目转写
* 编译时解析 UTF-8 或 GB18030 编码的 SDK 头文件，生成 FFI 绑定和 API/SPI 封装

## Installation
使用 `cargo add ctp2rs` 安装：

```sh
cargo add ctp2rs
```

如需试用本地源码，请在应用项目中指定本仓库的 `ctp-dyn` 目录：

```sh
cargo add --path /path/to/ctp2rs/ctp-dyn
```

## Usage

以下示例使用默认的 CTP v6.7.13（`v1alpha1` 和 `ctp_v6_7_13`）。动态库路径相对于运行时的工作目录，这里以仓库中的 `examples/channel/` 为例。

```rust
use ctp2rs::v1alpha1::MdApi;

fn main() {
    #[cfg(target_os = "macos")]
    let dynlib_path = "../../ctp-dyn/api/ctp/v6.7.13/v6.7.13_MacOS_20260529/thostmduserapi_se.framework/thostmduserapi_se";

    #[cfg(target_os = "linux")]
    let dynlib_path = "../../ctp-dyn/api/ctp/v6.7.13/v6.7.13_20260225_api_traderapi_se_linux64/thostmduserapi_se.so";

    #[cfg(target_os = "windows")]
    let dynlib_path = "../../ctp-dyn/api/ctp/v6.7.13/v6.7.13_20260225_winApi/thostmduserapi_se.dll";

    // 最后一个参数为 true 时使用生产模式，false 时使用测评模式。
    let mdapi = MdApi::create_api(dynlib_path, "./md_", false, false, true);
    println!("{}", mdapi.get_api_version());
}
```

Windows 和 Linux x86_64 用户可通过 `cargo build -p ctp2rs --features ctp_v6_7_16` 启用 CTP v6.7.16。使用该版本时，请将示例中的动态库路径同步切换到 [v6.7.16 目录](./ctp-dyn/api/ctp/v6.7.16)。交易虚表顺序已变化，不能混用 v6.7.13 的交易库。

切换 SDK 版本及使用自定义头文件的方法见 [ctp2rs 文档](./ctp-dyn/README.md)。

## Examples

仓库根目录执行 `cargo build` 默认构建 `ctp2rs`。各[示例](./examples)使用不同的 SDK feature，请按包单独构建，避免 `--workspace` 合并不兼容的版本。

```sh
cargo build -p channel
cargo build -p trader
```

运行前请查看各示例的 README，按要求设置工作目录和账号。[LocalCTP 示例](./examples/localctp)仅支持 Linux 和 macOS，未提供 Windows DLL。

### open-md-gateway

多源行情网关的实现 [open-md-gateway](https://github.com/pseudocodes/open-md-gateway)

通过对 [QAMD Gateway](https://github.com/QUANTAXIS/qautlra-rs/tree/master/qamdgateway) 进行重构，简化对 `ctp` 库的依赖和构建


## Associative Project

* **[ctp2rs-cli](https://github.com/pseudocodes/ctp2rs-cli)**：基于纯 Rust 头文件解析器（零 `libclang` / `bindgen` 依赖）的独立 Crate 生成工具。可根据用户提供的任意 CTP / CTP-Mini / CTP-SOPT SDK 头文件与 `ctp2rs.toml` Flavor 配置，直接展开生成扁平化、无 `build.rs`、无 Cargo feature 互斥的独立纯 Rust Crate（自带可运行的 SimNow 行情/交易验证示例），适合自定义封装风格、加速构建、或同进程加载多版本 CTP SDK 的场景。
* **[Go2ctp](https://github.com/pseudocodes/go2ctp)**：对应 Go 语言封装项目

## Roadmap

项目演进规划（含 `ctp2rs-codegen` 共享解析与生成引擎拆分计划）详见 [ROADMAP.md](./ROADMAP.md)。

## Acknowledgments 
[@ZerounNet](https://github.com/ZerounNet): Windows 开发环境适配

## 免责声明
本项目明确拒绝对产品做任何明示或暗示的担保。由于软件系统开发本身的复杂性，无法保证本项目完全没有错误。如选择使用本项目表示您同意错误和/或遗漏的存在，在任何情况下本项目对于直接、间接、特殊的、偶然的、或间接产生的、使用或无法使用本项目进行交易和投资造成的盈亏、直接或间接引起的赔偿、损失、债务或是任何交易中止均不承担责任和义务。


