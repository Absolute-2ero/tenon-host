# Tenon Host

Tenon 是面向单机应用的模块化运行框架。目标是让不同语言编写的程序通过统一的生命周期和轻量 RPC 协作。用户安装一个应用，开发者可以独立替换其中的模块。

**当前阶段：M2，软件包描述。** 库可以解析 [TOML 描述](docs/architecture/model.md#软件包描述格式)，或用 `PackageManifest::read_from` 从包根目录读取。它检查内核字段、身份、版本和命令路径形式，按命名空间保留扩展表。`PackageManifest::check_protocols` 可对照调用者提供的确切协议版本预检整包，不检查实际入口文件或运行时依赖。命令行仍只支持版本查询。尚不能安装、启动或连接模块；本文档描述的协议仍是草案，不代表已经发布的功能。

```bash
cargo run --locked -- --version
```

预期输出为 `tenon 0.1.0`。初期平台是 Linux，使用 Rust 2024；工具链、检查命令与贡献流程见[开发指南](CONTRIBUTING.md)。本项目采用 [Apache-2.0](LICENSE)。

## 从一次调用理解设计

一个计算应用需要 `demo.arithmetic`，但不知道由哪一种语言实现。宿主负责启动提供者，把所有获准、兼容且就绪的绑定交给应用。应用自己选择一个绑定，调用 `add`。如果提供者退出，旧绑定失效，不会悄悄指向另一个进程。

```text
消费者进程 ── call(binding, add, …) ──▶ Tenon ── invoke(…, add, …) ──▶ 提供者进程
```

Tenon 不定义业务账户、数据模型或者用户权限。第一版只承载管理员信任的本地模块，不是恶意代码沙箱，也不提供跨机器服务发现。

## 设计与进度

| 文档 | 内容 |
|---|---|
| [基础模型](docs/architecture/model.md) | 软件包、模块、服务、身份与版本 |
| [服务与生命周期](docs/architecture/runtime.md) | 服务发现、依赖解析、绑定、进程状态与故障恢复 |
| [配置、资源与部署管理](docs/architecture/management.md) | 配置、数据归属、权限、安装与升级 |
| [Tenon Protocol 1.0 草案](docs/protocol/README.md) | 宿主与模块之间的八种协议方法及完整调用示例 |
| [设计决策索引](docs/decisions/README.md) | D01–D39 的取舍和适用范围 |
| [开发路线](docs/roadmap.md) | 实现范围、里程碑与验收条件 |
| [开发指南](CONTRIBUTING.md) | 构建、测试、贡献与评审流程 |
