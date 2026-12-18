# Tenon Host

Tenon 是面向单机应用的模块化运行框架。目标是让不同语言编写的程序通过统一的生命周期和轻量 RPC 协作。用户安装一个应用，开发者可以独立替换其中的模块。

**当前阶段：M0，设计与工程骨架。** 只有版本查询可执行。尚不能安装、启动或连接模块；本文档描述的协议仍是草案，不代表已经发布的功能。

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

- [里程碑与验收边界](docs/roadmap.md)：先验证两种语言的互操作，再接入具体应用。
- [基础模型（1–3）](docs/architecture/model.md)：包、模块、身份和版本。
- [运行机制（4–6）](docs/architecture/runtime.md)：服务集合、绑定和模块状态机。
- [管理机制（7–9、11–12）](docs/architecture/management.md)：配置、资源、授权、交付与部署。
- [Tenon Protocol 1.0 草案（10）](docs/protocol/README.md)：八种方法与一条完整的调用链。
- [设计决策索引](docs/decisions/README.md)：D01–D39 的取舍和适用范围。
