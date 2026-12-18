
[![GitHub Site]][github] [![Crates.io Version]][crates.io] [![Rust DOC]][rust doc link]

[Crates.io Version]: https://img.shields.io/crates/v/ctp2rs
[crates.io]: https://crates.io/crates/ctp2rs
[Github Site]: https://img.shields.io/badge/Github-pseudocodes/ctp2rs-green&logo=github
[github]: https://github.com/pseudocodes/ctp2rs
[Rust Doc]: https://img.shields.io/docsrs/ctp2rs/latest
[rust doc link]: https://docs.rs/ctp2rs


# Ctp2rs

CTP、CTP-Mini 和 CTP-Sopt 的 Rust 绑定。**0.2.0** 使用纯 Rust 解析 SDK 头文件并生成绑定，构建时无需额外安装 LLVM 或 `libclang`。运行时通过 `libloading` 加载与所选 SDK 匹配的动态库。


## Usage

* **添加依赖**

使用 `cargo add ctp2rs` 安装，或在 `Cargo.toml` 中指定 `0.2.0`（使用 `0.1.x` 的项目不会自动跨版本升级到此版本）：

```toml
[dependencies]
ctp2rs = "0.2.0"
```

如需试用本地源码，请在应用项目中指定本仓库的 `ctp-dyn` 目录：

```shell
cargo add --path /path/to/ctp2rs/ctp-dyn
```

* **切换 CTP API 版本**

本项目仓库附带的 CTP 柜台版本
| version         | feature     | Linux | macOS | Windows |
| :-------------- | ----------- | ----- | ----- | ------- |
| ctp v6.7.2      | ctp_v6_7_2  | x     | x     | x       |
| ctp v6.7.7      | ctp_v6_7_7  | x     | x     | x       |
| ctp v6.7.13     | ctp_v6_7_13 | x     | x     | x       |
| ctp v6.7.16     | ctp_v6_7_16 | x64   |       | x64     |
| ctp-mini v1.7.0 | mini_v1_7_0 | x     |       | x       |
| ctp-mini v1.7.5 | mini_v1_7_5 | x     |       | x       |
| ctp-sopt v3.7.3 | sopt_v3_7_3 | x     |       | x       |
| ctp-sopt v3.7.5 | sopt_v3_7_5 | x     |       | x       |


完整 feature 列表见 [Cargo.toml](./Cargo.toml)。每次构建请选择一个 SDK 版本。

默认启用 `v1alpha1` 和 `ctp_v6_7_13`。关闭默认 feature 后需显式启用 API 层，例如 `v1alpha1`。如果只启用 API 层，构建脚本会使用 CTP v6.7.7。建议同时指定目标 SDK 版本。

CTP v6.7.13 和 v6.7.16 合并了生产和评测版本，调用 `create_api` 时需传入额外的 `is_production_mode` 参数。使用 `MdApiBuilder` 时可通过 `production_mode(false)` 选择评测模式。

**启用 CTP v6.7.16** 时，可保留默认 feature 并添加 `ctp_v6_7_16`。构建脚本优先选择 v6.7.16。macOS 请继续使用默认的 v6.7.13。

```toml
[dependencies]
ctp2rs = { version = "0.2.0", features = ["ctp_v6_7_16"] }
```

v6.7.16 调整了交易虚表顺序。编译后必须加载同版本的动态库。仓库中的库文件位于以下目录，发布的 crate 不包含动态库。

- Windows x86_64 使用 `ctp-dyn/api/ctp/v6.7.16/v6.7.16_20261103_winApi/` 下的 `thostmduserapi_se.dll` 和 `thosttraderapi_se.dll`。
- Linux x86_64 使用 `ctp-dyn/api/ctp/v6.7.16/v6.7.16_20261103_api_traderapi_se_linux64/` 下的 `thostmduserapi_se.so` 和 `thosttraderapi_se.so`。

新版行情仅支持 TCP。交易端新增按价格查询最大报单数量的 `req_qry_max_order_volume_with_price`、查询合约交易限制的 `req_qry_instr_trade_limit`，以及预埋报单和撤单通知 `on_rtn_parked_order`、`on_rtn_parked_order_action`。

当前已实现动态链接库的无版本依赖加载方案, Demo 可查看 [example/insecure](../examples/insecure/)，这可能是跨版本兼容封装的极限解决方案 

* **环境变量动态依赖构建**

通过环境变量 `CTP_API_INCLUDE_DIR` 可以在构建项目时指定所依赖的 CTP API 版本，有以下约定
  * 环境变量一般设定为绝对路径, 或者以当前构建目录为基准的相对路径
  * 头文件和 `error.xml` 支持 UTF-8 和 GB18030，构建时自动识别编码
  
```shell
CTP_API_INCLUDE_DIR=/absolute/path/to/your/ctp/api/ \
cargo build -p ctp2rs --no-default-features --features "v1alpha1,dynlib,union"
```

* **基本样例**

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


## Examples
在仓库根目录使用 `-p` 单独构建[示例](../examples)，避免合并不同 SDK 的 feature。运行方式和工作目录见对应示例的 README。

```sh
cargo build -p channel
```
- [channel](../examples/channel/): 采用 channel 来获取行情，支持 MacOS 以及 Linux 
- [localctp](../examples/localctp/) 通过共享内存导入行情并模拟交易，仅支持 Linux 和 macOS，未提供 Windows DLL
- [openctp](../examples/openctp): 连接 openctp 模拟平台的行情以及交易样例，支持 MacOS 以及 Linux 
- [insecure](../examples/insecure): 可跨版本加载动态方案 POC Demo, 适用 Linux
- [tts_sopt](../examples/tts_sopt): ctp-sopt 连接 openctp 股票期权仿真环境 demo 
- [trader](../examples/trader/): 纯交易端示例（不启用行情），channel 事件驱动串联完整链条
  
### open-md-gateway

一个多源行情网关的实现 [open-md-gateway](https://github.com/pseudocodes/open-md-gateway)

通过对 [QAMD Gateway](https://github.com/QUANTAXIS/qautlra-rs/tree/master/qamdgateway) 进行重构，简化对 `ctp` 库的依赖和构建

### ctp2rs-cli

配套独立 Crate 代码生成工具 [ctp2rs-cli](https://github.com/pseudocodes/ctp2rs-cli)

采用纯 Rust 头文件解析器（零 `libclang` / `bindgen` 依赖），将任意分支的 CTP / CTP-Mini / CTP-SOPT SDK 头文件直接展开为扁平化、无 `build.rs`、无 Cargo feature 互斥的独立纯 Rust Crate，支持通过 `ctp2rs.toml` 定制封装样式（Flavor）、多目录无 feature 变体合并，并内置可运行的 SimNow 行情/交易验证示例。


## Related Projects
|     |    **项目名称**    | **链接**                                                                                           |                       **crate**                       | **支持平台** | **关系/特点**                                                                                                                                                                                   |
| --- | :----------------: | :------------------------------------------------------------------------------------------------- | :---------------------------------------------------: | :----------: | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   |   WiSaGaN/ctp-rs   | [github.com/WiSaGaN/ctp-rs](https://github.com/WiSaGaN/ctp-rs)                                     |                          N/A                          | Win64/Linux  | 采用 vtable 映射实现 C++ 类的方法调用, 已归档不在 github 更新                                                                                                                                   |
| 2   | SheldonNico/ctp-rs | [github.com/SheldonNico/ctp-rs](https://github.com/SheldonNico/ctp-rs)                             |                          N/A                          | Win64/Linux  | 采用 C++ wrapper 代码作为桥接辅助封装; 20250630 后参考 `ctp2rs` 构建方式，支持了环境变量头文件编译，由 rust 重写 python 构建代码                                                                |
| 3   |     rust-share     | [github.com/mineralres/rust-share](https://github.com/mineralres/rust-share)                       |                          N/A                          | Win64/Linux  | 首个提供了构建时解析 CTP 头文件并生成 Rust 封装代码的功能的项目，同时提供了异步 Stream 调用接口功能                                                                                             |
| 4   |   gqf2008/ctp-rs   | [github.com/gqf2008/ctp-rs](https://github.com/gqf2008/ctp-rs)                                     |                          N/A                          | Win64/Linux  | 类似`2`, 采用 C++ 代码辅助封装                                                                                                                                                                  |
| 5   |     libctp-sys     | [github.com/unknown-marketwizards/libctp-sys](https://github.com/unknown-marketwizards/libctp-sys) |   [libctp-sys](https://crates.io/crates/libctp-sys)   | Win64/Linux  | 类似`2`, 采用 C++ 代码辅助封装                                                                                                                                                                  |
| 6   |   kozyn/ctp-rust   | [github.com/kozyan/ctp-rust](https://github.com/kozyan/ctp-rust)                                   |                          N/A                          | Win64/Linux  | `2` 的分支项目                                                                                                                                                                                  |
| 7   |     ctp-alone      | [github.com/calebx/ctp-alone](https://github.com/calebx/ctp-alone)                                 |                          N/A                          | Win64/Linux  | `1` 的分支项目                                                                                                                                                                                  |
| 8   |      ctp-sys       | [https://github.com/daedalus2022/ctp-sys](https://github.com/daedalus2022/ctp-sys)                 |      [ctp-sys](https://crates.io/crates/ctp-sys)      | Win64/Linux  | rust-share 的分支实现                                                                                                                                                                           |
| 9   |    ctp-futures     | [github.com/baiguoname/ctp-futures](https://github.com/baiguoname/ctp-futures)                     |  [ctp-futures](https://crates.io/crates/ctp-futures)  | Win64/Linux  | rust-share 的分支实现                                                                                                                                                                           |
| 10  |    localctp-sys    | [github.com/WhisperCapital/localctp-sys](https://github.com/WhisperCapital/localctp-sys)           | [localctp-sys](https://crates.io/crates/localctp-sys) | Win64/Linux  | rust-share 分支实现，作者重写了封装代码生成模块，扩展性较强，仅适配 LocalCTP, 不支持官方版本                                                                                                    |
| 11  |        RTP         | [github.com/glacierx/RTP](https://github.com/glacierx/RTP)                                         |         [rptx](https://crates.io/crates/rtpx)         |    Linux     | `1` 分支实现, 仅实现了 TraderApi 绑定                                                                                                                                                           |
| 12  |    rn7s2/ctp-rs    | [https://github.com/rn7s2/ctp-rs](https://github.com/rn7s2/ctp-rs)                                 |       [ctp-rs](https://crates.io/crates/ctp-rs)       | Win64/Linux/MacOS  | 原名 `ctp4rs` 后占据 `ctp-rs` crate, 高度定制化的静态 C++ 代码辅助封装，采用了 `cxx-build` 作为 C++ 代码桥接工具, 仅支持 ctp 最新版本, [2026-05] 之后添加 MacOS/localctp 支持 |
| 13  |      myctp-rs      | [https://github.com/shawn666liu/myctp-rs](https://github.com/shawn666liu/myctp-rs)                 |                          N/A                          | Win64/Linux  | 基于作者的纯 C 封装项目 [ftdc2c_ctp](https://github.com/shawn666liu/ftdc2c_ctp) 之上的 Rust 封装，项目尝试提供多种高度抽象的封装范式，编译构建较为繁琐，建议采用大模型解读                      |
| 14  | deepissue/ctp-rust | [https://github.com/deepissue/ctp-rust](https://github.com/deepissue/ctp-rust)                     |     [ctp-rust](https://crates.io/crates/ctp-rust)     | Linux/MacOS  | [2025-09-25]项目封装方案估计由大模型提供，未清晰理解 CTP 具体环境和业务状态，仅从 rust 语言层面提供了技术封装方案，接口 api 函数未全部实现封装，代码存有 TODO, MacOS 接口封装无法通过穿透式认证 |


### Potential Issues
* 以上项目均为静态编译项目，构建过程中需要二进制库参与编译，项目运行时需要通过环境变量指定动态库加载位置
* 当 CTP 升级版本时，开发者需要自行重新构建项目，用以升级依赖的 Cpp 头文件和依赖库
* 同上，当需要切换 CTP API 供应商柜台时，部署时需要通过环境变量替换动态库，无法在同一个进程中访问多种柜台
* 较少项目支持 MacOS 平台
  
  
## Development Environment

安装 Rust 工具链及目标平台所需的链接器后，在仓库根目录构建。默认构建 `ctp2rs`，示例按需单独构建。

```shell
cargo build
cargo build -p ctp2rs --features ctp_v6_7_16
cargo test -p ctp2rs --features ctp_v6_7_16
```

## Notice
自动生成代码在构建中移入 `OUT_DIR` 目录, 项目中保留的文件实际不参与编译构建，仅作为参考展示

## Acknowledgments 
[@ZerounNet](https://github.com/ZerounNet): Windows 开发环境适配

## Reference 

【1】*[OpenCTP](http://openctp.cn/download.html): 类上期技术 `Simnow` 开放模拟环境*

【2】*[LocalCTP](https://github.com/dearleeyoung/LocalCTP): 部署于本地的仿 CTP 项目*

【3】*[Go2CTP](https://github.com/pseudocodes/go2ctp): Go 语言加载动态库 CTP 接口封装*  

