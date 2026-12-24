# AGENTS.md — ctp2rs

## 项目概述

ctp2rs 是上海期货信息技术公司 CTP/CTP-Mini/CTP-Sopt 接口的 Rust 原生封装。采用 `libloading` 在运行时动态加载 CTP 动态库（.so/.dll/.framework），通过 feature flag 切换不同柜台版本。

## Agent 行为约束

### 禁止

- **不要修改** `ctp-dyn/src/v1alpha1/generated/` 下的任何文件（仅供展示参考，不参与编译）
- **不要修改** `ctp-dyn/api/` 下的 C++ 头文件或预编译动态库
- **不要编辑** `build.rs` 生成到 `OUT_DIR` 的产物
- **不要假设接口签名** — 不同 feature/平台生成的接口数量和参数各不相同
- **不要在手写代码中引入不必要的 unsafe** — unsafe 应集中在 `ffi.rs` 和 codegen 生成的代码中

### 必须

- 修改 codegen 逻辑时，改 `ctp-dyn/codegen/` 下的源码，而非生成产物
- 修改接口行为前，先判断是 codegen 问题还是手写代码（`builder.rs`/`ffi.rs`）问题
- 添加新功能时，参考 `examples/` 下的现有模式
- 变更后运行 `cargo build -p ctp2rs` 验证编译通过

## Workspace 结构

```
ctp2rs/
├── ctp-dyn/          # 核心 crate（发布名 ctp2rs）
│   ├── build.rs      # 编译期代码生成入口
│   ├── codegen/      # 纯 Rust 头文件解析、FFI 绑定与 API/SPI 生成
│   ├── api/          # 各版本 CTP/Mini/Sopt 的 C++ 头文件和预编译动态库
│   └── src/
│       ├── ffi.rs    # 公共 FFI 工具（GB18030 编解码、字符串转换等）
│       └── v1alpha1/ # 版本化接口模块
│           ├── mod.rs       # 通过 include!(concat!(env!("OUT_DIR"), ...)) 引入生成代码
│           ├── builder.rs   # 手写的 builder 辅助代码
│           └── generated/   # ⚠️ 仅供展示，不参与实际编译
├── ctp-vt/           # 空占位 crate，暂无实现，可忽略
├── examples/         # 使用示例（多个独立 crate）
│   ├── channel/      # 基于 channel 的行情示例
│   ├── insecure/     # 跨版本动态加载实验（Linux）
│   ├── localctp/     # LocalCTP 本地模拟示例（仅 Linux 和 macOS）
│   ├── openctp/      # OpenCTP 开放平台示例
│   ├── trader/       # 交易端示例
│   └── tts_sopt/     # TTS 股票期权示例
└── Cargo.toml        # workspace 根配置
```

## 代码生成机制

`ctp-dyn/build.rs` 在编译期调用 `ctp-dyn/codegen/` 中的纯 Rust 代码生成器。构建绑定无需安装 LLVM 或 libclang。运行时仍需提供与所选 SDK 和平台匹配的动态库。

1. `build.rs` 通过 `get_sdk_path()` 选择 SDK 目录。有效的 `CTP_API_INCLUDE_DIR` 可覆盖该路径，使用自定义头文件时仍需选择匹配的 feature。
2. `codegen/mod.rs` 的 `parse_sdk_dir()` 从 `ThostFtdcMdApi.h` 和 `ThostFtdcTraderApi.h` 开始解析。`encoding.rs` 自动识别 UTF-8 和 GB18030，`preproc.rs` 处理包含文件和条件宏。
3. `lexer.rs`、`cpp_parser.rs` 和 `expr.rs` 解析声明与表达式，构造 `ir.rs` 定义的 `SdkIr`。
4. `bindings.rs` 从 `SdkIr` 生成 FFI 类型和虚表。`parser.rs` 提取 API/SPI 方法及参数信息，`generator.rs` 生成 Rust 封装。
5. `errors.rs` 和 `naming.rs` 根据可选的 `error.xml` 生成错误码及模块声明。

生成文件位于 Cargo 的 `OUT_DIR`。`ctp-dyn/src/v1alpha1/mod.rs` 通过 `include!()` 引入下列文件。查看实际生成路径可用 `cargo build -p ctp2rs --message-format=json`，查找对应的 `build-script-executed` 消息中的 `out_dir`。

| 生成文件 | 内容 |
| --- | --- |
| `bindings.rs` | 常量、枚举、类型别名、`#[repr(C)]` 结构体和虚表 |
| `mdapi.rs`、`traderapi.rs` | `MdApi` 和 `TraderApi` 的请求方法 |
| `mdspi.rs`、`traderspi.rs` | `MdSpi` 和 `TraderSpi` 回调及 FFI 桥接 |
| `mod.rs`、可选的 `error.rs` | 生成模块的入口及 `CtpError` 错误码 |

需要将 SPI 回调转换为事件时，参考 `examples/channel` 或 `examples/localctp` 中的通道实现。

## SPI 所有权与关闭顺序

以下规则同时适用于 `MdApi` 和 `TraderApi`。保留 `register_spi` 的裸指针签名及 `release(&self)`、`join(&self)` 接口。

- 调用者拥有用户 SPI。通常在 `init()` 前注册一次，保证地址稳定、回调对 `&mut self` 的访问独占。库只回收 `SpiExt`。替换注册会立即回收旧桥接对象，必须先确保旧回调已停止且不会再次进入。
- 优先保留 `Box` 并传入 `&raw mut *spi`。若使用 `Box::into_raw`，由原所有者在确认回调停止后用原指针执行一次 `Box::from_raw`。从 `Arc` 或借用取得的指针不能这样回收。
- 正常关闭时，先停止新请求和 SPI 反向请求，等在途调用返回，解除可能阻塞回调的通道等待，再由外部控制线程调用 `release()` 或让最后一个 API 句柄执行 `Drop`。确认回调全部结束后再销毁用户 SPI。提前返回和异常展开也应遵守这个顺序。
- SPI 可以持有 `Arc<TraderApi>` 或 `Arc<MdApi>`。外部线程须保留强引用并协调关闭，避免在回调中调用 `release()`、`join()` 或销毁最后一个未关闭的 API 句柄。释放后所有句柄都应停止访问原厂对象。重复 `release()` 只防止重复释放，不能用作等待关闭完成的同步点。
- 未显式释放时，`Drop` 注销 SPI 并调用原厂 `Release`。显式释放后，`Drop` 跳过这两步。两条路径最终都回收桥接对象并卸载动态库。
- 常规示例省略 CTP `join()`。它只等待线程，不主动关闭，也不设置 `released`。已核对的 Linux CTP 6.7.13 在 `Release` 内部等待同一线程。避免重复 `join()` 或与 `release()`、隐式 `Drop` 串联或并发。Rust 的 `JoinHandle::join()` 等待应用线程，含义不同。
- 参考 `examples/channel` 的自动析构和 `examples/trader` 的显式关闭。修改这些约定时同步检查 `codegen/generator.rs` 的生成注释和 `src/v1alpha1/builder.rs` 的两个 `Drop` 实现。

## 版本与 Feature Flag

- 默认启用 `v1alpha1` 和 `ctp_v6_7_13`。关闭默认 feature 时，显式选择 API 层和一个 SDK 版本。只选择 API 层时会回退到 CTP v6.7.7。
- CTP 支持 `ctp_v6_7_2`、`ctp_v6_7_7`、`ctp_v6_7_13` 和 `ctp_v6_7_16`。后两者启用 `union`，调用 `create_api` 时需要额外的生产模式参数。
- `ctp_v6_7_16` 仅支持 Windows 和 Linux x86_64，优先于默认的 `ctp_v6_7_13`。两个版本的交易虚表顺序不同，运行时加载的动态库必须与绑定版本一致。
- Mini 支持 `mini_v1_7_0` 和 `mini_v1_7_5`，Sopt 支持 `sopt_v3_7_3` 和 `sopt_v3_7_5`。各版本的平台支持情况见 `ctp-dyn/README.md`。
- 根目录默认构建 `ctp2rs`。示例使用不同 SDK，请用 `-p` 逐个构建。`--workspace` 会合并互不兼容的 SDK feature。

## 编码约定

- 手写 Rust 代码使用标准 `snake_case` 命名。
- 将必要的 FFI unsafe 操作集中在 `ffi.rs` 和生成的代码中，手写接口优先提供安全封装。
- 运行时字符串转换使用 `ffi.rs` 的 GB18030 工具函数。构建期读取头文件和 XML 使用 `codegen/encoding.rs`。
- README 中的行情示例保留各平台的动态库路径和直接调用 `MdApi::create_api` 的方式。

## 常见任务路径

| 任务 | 起点 |
| --- | --- |
| 修改预处理、C++ 解析或中间表示 | `ctp-dyn/codegen/preproc.rs`、`cpp_parser.rs`、`ir.rs` |
| 修改 FFI 布局或虚表 | `ctp-dyn/codegen/bindings.rs` |
| 修改 API/SPI 参数映射或生成逻辑 | `ctp-dyn/codegen/parser.rs`、`generator.rs` |
| 修改动态库加载、实例创建或释放 | `ctp-dyn/src/v1alpha1/builder.rs` |
| 修改运行时字符串处理 | `ctp-dyn/src/ffi.rs` |
| 修改错误码生成 | `ctp-dyn/codegen/errors.rs`、`naming.rs` |
| 调整 SDK 支持范围 | 核对 `ctp-dyn/Cargo.toml`、`build.rs`、示例的 feature 转发和平台分支，同步 README 和 CHANGELOG |
| 添加示例 | 参考 `examples/channel` 的独立 crate 结构 |

## 测试与验证

```sh
# 工作区默认成员及核心库
cargo build
cargo build -p ctp2rs
cargo test

# 用另一套 SDK 验证不同的接口签名
cargo build -p ctp2rs --no-default-features --features v1alpha1,ctp_v6_7_7

# Windows / Linux x86_64 下验证 v6.7.16 的交易虚表、结构体布局与错误码
cargo test -p ctp2rs --features ctp_v6_7_16

# 单独构建受影响的示例
cargo build -p channel
cargo build -p openctp
cargo build -p openctp --no-default-features --features ctp_v6_7_2
```

修改代码生成器后，建议在同一平台和相同 SDK 下对比变更前后的生成文件，重点检查结构体布局、枚举表示、虚表顺序和方法签名。运行示例前请查看对应 README，确认工作目录、动态库和前置服务器配置。
