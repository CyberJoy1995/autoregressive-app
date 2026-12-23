# autoregressive-app

> 自回归应用研究底座：面向个体持续演化的三层系统架构、端云自回归容器与 Rattle/AnTT 形式化契约参考实现。
>
> An experimental foundation for **Autoregressive Applications** — persistent software systems whose data schemas, deterministic rules, and user interfaces evolve continuously from real user behavior across local devices, isolated autoregressive containers, and elastic backends.

[![CI](https://github.com/CyberJoy1995/autoregressive-app/actions/workflows/ci.yml/badge.svg)](https://github.com/CyberJoy1995/autoregressive-app/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](Cargo.toml)

---

## 背景与核心构想

传统应用建立在静态数据库和预编译界面之上，稳定但僵化；对话式 AI 应用表达自由，却因状态弥散、无持久化可操作对象而稳定性极差。

**自回归应用（Autoregressive Application）** 将结构状态表示为五元组 $A_t = (S_t, D_t, R_t, U_t, C_t)$，并严格隔离两个独立时间尺度：

- **白天确定性步进（$k \to k+1$）**：用户点击、录入、改期、记账全部由本地确定性引擎处理，不调用大模型，模型推理延迟严格为 **0 ms**，断网照常工作；同时在本地静默记录行为轨迹。
- **夜间自我回归（$t \to t+1$）**：设备空闲窗口读取只读快照与行为轨迹，无需用户手写提示词，由 AI 层协同推演数据模式、业务规则与界面布局的增量补丁及数学证明，经独立校验层验收后于次日交由用户确认启用，并支持不丢失新写入事实的无损回退。

![从内容分发到软件形态](docs/assets/fig-00-opening-douyin-to-app.png)

---

## 真实演化形态（以日期管理应用为参考标本）

所有用户最初安装的是同一套不可卸载的基础日历。随着日常自然使用，应用会在本地端、自回归容器与服务端同步分化出符合不同个体习惯的结构与界面：

| Apple iOS 演进实景 | 微信轻应用演进实景 |
| :---: | :---: |
| ![Apple iOS UI 原型](docs/assets/fig-07-apple-seed-to-evolution.png) | ![微信轻应用 UI 原型](docs/assets/fig-08-wechat-morning-capsule.png) |

---

## 系统架构与端云配套体系

### 1. 应用内部三层架构与独立证明校验层

- **AI 层**：离线演化编译器与证明生成器，无权直接写入生产数据库，也无权直接操作 DOM。
- **独立证明校验层**：负责语义类型检查、L0/L1/L2 能力令牌核验、逐项目观测守恒验证与沙箱干跑。
- **动态数据层**：不可变核心事实流 + 增量视图维护（IVM） + 分层有界 Datalog，确保回退旧界面时不丢失新写入事实。
- **动态 UI 层**：不可卸载稳定基座 + 空间锚定动态槽位 + 布局约束求解。

![三层核心架构与权责边界](docs/assets/fig-04-three-layer-boundary.png)

### 2. 用户本地端、自回归容器与自回归服务端

当每个个体都在运行独立演进的应用版本时，传统的固定中心表与统一业务 API 不再适用。本仓库围绕 **本地端 + 自回归容器 + 自回归服务端** 组织配套底座：

![端云自回归基础设施](docs/assets/fig-06-client-container-server.png)

### 3. 连续演化的观测守恒与无损回退

在跨版本结构演进（例如自由职业者从单字段 `paidFen` 无损拆分为多笔 `Payment` 明细）中，系统逐项目校验总额守恒、对缺失历史日期显式保留 `Unknown`，并通过底层不可变事实流支持回退至旧界面后依然展示精确合计金额：

![逐项目守恒与无损回退](docs/assets/fig-10-migration-and-rollback.png)

---

## 仓库目录结构

```text
autoregressive-app/
├── Cargo.toml                        # 纯 Rust 标准库工作区（零外部依赖即可验证）
├── LICENSE                           # Apache-2.0
├── .github/workflows/ci.yml          # 自动测试与 Rattle/AnTT 契约存在性检查
├── kernel/
│   ├── rattle/
│   │   ├── migration_conservation.rtl # Rattle 契约：逐项目迁移守恒与超额收款拦截
│   │   ├── interval_overlap.rtl       # Rattle 契约：RFC 5545 半开时间区间 [start, end)
│   │   └── capability_guard.rtl       # Rattle 契约：能力子集防提权
│   └── antt/
│       └── Conservation.antt          # AnTT 依赖类型逐项目守恒引理
├── crates/
│   ├── semantic-ir/                  # 强依赖类型语义图 IR、显式语义类型、单节点错误诊断与 L0/L1/L2 能力令牌
│   ├── fact-engine/                  # 不可变事实流、IVM 兼容视图、逐项目迁移守恒、有界 Datalog 与区间冲突
│   ├── container/                    # 自回归容器：个体隔离沙箱、证明门控、双版本干跑、原子切换与无损回退
│   ├── evolution/                    # 夜间自我回归引擎：无提示词行为模式挖掘、净收益 J(Δ) 核算与晨间摘要
│   └── server/                       # 自回归服务端（ar-server）：按个体版本提供同步/演化 API 并托管日历前端
├── apps/calendar/                    # 与本地 Rust 自回归容器直连的日期管理参考客户端
├── benchmarks/                       # 四角色零提示词分化、逐项目守恒与无损回退集成测试套件
└── docs/assets/                      # 架构图与 UI/UX 渲染原型
```

---

## 快速运行与测试

核心工作区仅依赖 Rust 标准库（Rust 2024 edition），无需拉取外部 crate 即可直接编译、跑通测试并启动本地服务端：

```bash
# 1. 运行全部单元测试与四角色零提示词自主分化集成测试
cargo test --workspace -- --nocapture

# 2. 启动本地自回归容器与服务端（监听 http://127.0.0.1:8787）
cargo run -p ar-server
```

启动 `ar-server` 后，在浏览器访问 `http://127.0.0.1:8787` 即可操作实时运行在 Rust 自回归容器上的参考日历，也可直接调用 HTTP API：

- `GET /api/state?user=default` — 读取指定个体容器当前版本、事实流与物化投影
- `POST /api/seed-freelancer?user=default` — 注入自由职业者白天自然使用记录
- `POST /api/nightly?user=default` — 触发夜间自我回归生成候选演进包与净收益评分
- `POST /api/commit?user=default` — 校验并原子激活新结构版本（含 v1 → v2 无损迁移）
- `POST /api/pay?user=default&project=P1024&fen=200000` — 执行白天 0ms 确定性收款事务（自动拦截超额收款）
- `POST /api/rollback?user=default&rev=0` — 无损回退视图至指定历史版本（保留全部已写入事实）

### 已验证的核心测试覆盖

- `semantic-ir`：拦截人民币元与分混算（单节点路径报错）、拦截枚举与本地日期比较、验证 RFC 5545 相邻半开区间不重叠、拦截未授权能力提权。
- `fact-engine`：验证逐项目迁移总额守恒与幂等性、历史缺失日期保留 `Unknown`、拦截超额收款、验证有界 Datalog 下游阻塞传播并拒绝 `A → B → C → A` 循环依赖。
- `container`：验证未签名与越权演进包拦截、双版本沙箱干跑、以及回退旧界面后新写入收款明细完整留存。
- `benchmarks/tests/sim_180d.rs`：验证自由职业者、考研学生、多项目经理与双娃家庭四个独立个体容器从完全相同的 `v0` 日历出发，零提示词自主分化并满足全部不变量。

---

## 关于 Rattle 与 AnTT 形式化验证说明

`kernel/rattle/` 与 `kernel/antt/` 面向 [Anthropic Rattle](https://github.com/anthropics/rattle) 及依赖类型证明助手 AnTT 编写核心契约。截至 2026 年 12 月，Rattle 仍为 Linux x86-64 研究预览（尚不支持 Wasm，官方不建议直接用于生产环境）。因此本项目采用分层推进策略：

1. 本地与跨平台运行时由 Rust 确定性内核执行全部前提检查与事务不变量守卫；
2. 离线受控 Linux x86-64 环境对接 Rattle + AnTT，持续推进通用演进算法（模式兼容、逐项目迁移守恒、半开区间运算、能力子集收缩）的形式化证明与差分测试。

---

## 研究里程碑

1. **里程碑一（已完成基础底座）**：建立五元组状态、语义图 IR、不可变事实流 + IVM、自回归容器、基础服务端与首批 Rattle/AnTT 契约规格。
2. **里程碑二（进行中）**：接入真实本地/云端模型进行夜间行为模式挖掘与结构化语义图生成，完善端云增量事实同步与跨个体双向协作投影。
3. **里程碑三（规划中）**：构建 180 天连续演化、多自然语言与多程序表示（Python / TS / JSON Schema / 语义图 IR / Rattle）公开评测基准，系统量化长期演化的正确性、操作效率与算力能耗成本。

## License

Apache License 2.0 — 详见 [LICENSE](LICENSE)。
