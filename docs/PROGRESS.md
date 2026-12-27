# 阶段 1 开发报告

**状态　工程初始化和跨平台 CI 已通过，等待负责人验收。** 需求基线 V0.4。按授权停在阶段 1。当前可运行的是开发连接检查页面，业务范围以 [阶段计划](DEVELOPMENT.md) 为准。

## 本轮交付

- [x] 采纳 Q1–Q8，复核 16 份项目文档的本地引用、决策覆盖、旧条款、协议 JSON 示例和阶段顺序。补齐成员期间、并发审批、状态、权限、举报及证据留存、WS 撤权和 2 核 2 GB 评估方案。
- [x] frontend 以 Vue 3、Router、Pinia、严格 TypeScript、Vite、Tailwind 和 shadcn-vue Button 提供开发检查和失败重试。接口走同源代理。
- [x] backend 建立 Axum 版本端点、启动参数校验、结构化启动日志、utoipa 契约验证、SQLx 开发检查。WS 编译特性已验证，未注册聊天路由。
- [x] compose.yaml、.env.example、scripts 提供回环绑定的 PostgreSQL 17、命名卷、健康检查及随机口令初始化。未创建业务表、未应用迁移。版本端点不依赖数据库。
- [x] 提交 npm 与 Cargo 锁文件、Git 忽略规则、Linux / Windows CI 矩阵和 [本地运行说明](../README.md)。

## 实测结果

当前云端为 Linux，使用 Node 24.22.3、npm 11.19.1、Rust 1.101.0、Compose 2.40.3、PostgreSQL 17.12 和 Chromium 156。初次构建后从干净 Git 克隆重跑，重新执行 npm ci，复用 Cargo 编译缓存。以下为本地实测，没有把远端 CI 或业务验收计入。

| 检查 | 结果及范围 |
|---|---|
| Vue | ESLint 零警告，Prettier、严格 vue-tsc 和 Vite build 通过。Vitest 2 文件共 8 项通过，含无效响应、错误状态、组件失败和双击重试。 |
| Rust | cargo fmt --check、Clippy 全目标拒绝警告、cargo test --locked --all-targets、Release 构建通过。3 项测试覆盖地址校验、版本与 OpenAPI 一致、未知路由及非法方法。 |
| 浏览器 | 4 项 Playwright 通过。375、768、1440 px 无横向溢出，开发代理返回真实版本，单次中断后重试成功。另以 Vite preview 加 Rust Release 检查桌面与手机截图。 |
| 数据库 | Compose 校验通过，真实容器健康，重建容器前后 pg_control_system 集群标识相同。SQLx 查询验证库名和参数绑定。未测试业务记录持久化。 |
| 供应链 | npm audit 全树 0 项，cargo-audit 0.23.0 对锁文件扫描未报告已知漏洞。actionlint 1.7.12 静态校验通过。 |
| 本地配置 | 连续运行初始化脚本保留已有 .env。Git 忽略本机秘密、构建和测试产物。 |

## GitHub Actions 验证

阶段 1 工程提交 `9b5a874` 的 GitHub Actions 运行 `52090234868` 由推送触发，两项任务均成功。

| 运行环境 | 通过的检查 |
|---|---|
| Ubuntu 与 Windows | npm 安装、ESLint、Prettier、8 项 Vitest、类型检查、前端构建和 npm 审计，Rust 格式、Clippy、3 项 Rust 测试和 Release 构建。 |
| 仅 Ubuntu | RustSec 审计、Compose 配置和 PostgreSQL 启动、SQLx 连接与参数绑定、4 项 Chromium 浏览器测试。 |

Windows 任务没有运行 Docker 数据库及浏览器测试。两个环境的重复用例仅计一次，共 15 项自动化测试。

## 修复与限制

- TypeScript 最新主版本超出当前 lint 依赖支持范围，选用兼容的 6.0.3。图标包改用维护中的 @lucide/vue。初次审计发现测试辅助库间接引入 5 个中危项，改用 Vue 原生挂载和 jsdom，组件测试保留，复查通过。
- [x] 本地复查发现上一次 Playwright 退出后留下 Vite 锁。改为向两个开发进程发送 SIGINT 并等待清理。Linux 连续两轮各 4 项通过，两轮结束均无残余 Vite 锁文件。前端格式、类型、静态检查和构建复验通过。
- [x] GitHub 仓库授权已生效，初次推送遇到的 403 已解决。已核对私有仓库 bgllj/campus-platform 的 main 分支、提交编号和文件树。
- [ ] 无生产部署、压力测试或容量结论。数据库迁移、完整 OpenAPI、健康探针、安全业务、认证、站内组队和实时聊天均归后续阶段。
- [ ] 等待负责人验收。获准后阶段 2 再建立数据库迁移、运行时连接池、统一错误、请求 ID 和健康探针。
