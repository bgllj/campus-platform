# 计算机协会 · 阶段 4 开发报告

**前端设计系统与基础布局已完成，等待验收。** 工程版本 0.4.0，需求基线 V0.4。按[本地运行说明](../README.md)可复现。[阶段 5](DEVELOPMENT.md) 尚未开始。

## 用户可见的变化

- [x] 访客打开 / 即可看到协会名称、简介、入会说明和功能入口。首页、找队友、找工具三项导航在手机上固定在底部，平板与桌面位于顶栏。
- [x] 登录、注册和密码找回保留独立布局。登录后回到原入口，/me 可修改资料与退出。资料、通知和队伍群聊入口在验证会话之前不挂载私有页面。
- [x] 入会流程和官方渠道尚未公布。找队友、找工具、通知和群聊只有导航与未开放说明，不提供真实列表、报名、申请、推送或聊天。
- [x] 账号服务失败可单独重试，公开入口不受影响。/dev 保留版本、数据库状态和接口文档，未知路径可返回首页。

## 工程变更

| 主要文件 | 用途 |
|---|---|
| frontend/src/App.vue、router.ts、components/SiteHeader.vue | 全局页面框架、路由拆包、标题、键盘跳转、返回焦点、标签页会话重验。 |
| styles.css、components/ui、AvatarChoice.vue、AccountAvatar.vue | 调色、字号、间距、按钮、表单、状态、头像与操作反馈，详见[设计规范](UI_DESIGN.md)。 |
| pages/HomePage.vue、SectionPage.vue、AccountPage.vue、ProfilePage.vue、EnvironmentCheck.vue | 公开入口、说明和恢复路径、账号流程与诊断。软盘和工具箱均为新绘制的 SVG。 |
| lib/account.ts、api.ts、health.ts、version.ts | 站内路径白名单、取消请求、超时、错误提示、旧响应丢弃。 |
| tests/unit/session.test.ts、tests/e2e/layout.spec.ts、account.spec.ts | 状态机、无障碍规则、键盘、断点、故障、真实登录回跳、超长昵称和跨标签页退出。 |
| backend/Cargo.toml、Cargo.lock、frontend/package.json 和锁文件、[OpenAPI](openapi.json) | 升级版本，前端新增测试依赖 @axe-core/playwright。11 条路径和 12 个操作不变。 |

本阶段没有数据库结构变动，沿用迁移 0001–0003 和五张应用表。后端权限校验、单实例架构、服务端会话和在校资格预留接口保持不变。

## 测试记录

在本地 Linux 执行 **73 项不同的自动化测试**。实库命令重复执行的 Rust 单测只计一次。远端结果以当前提交的 GitHub Actions 为准。

| 项目 | 结果 | 说明 |
|---|---|---|
| Rust | 16 通过 | HTTP、权限、契约、配置、凭据与日志安全。 |
| PostgreSQL | 12 通过 | 11 项实库集成测试与 1 项头像授权实库测试。包含迁移、并发注册、会话和撤权。 |
| Vitest | 21 通过 | 14 项既有测试与 7 项新增测试，覆盖回跳、取消、错误、会话与写入。 |
| Chromium | 24 通过 | 320、375、390、640、768、1024、1440 px，键盘、减弱动效、标签页、网络故障、密码重置与未登录访问。注册与重置使用独立数据库、Mailpit 和真实冷却时间。 |
| axe | 包含在浏览器用例内 | 抽查首页、入会对话框、登录、注册、找回密码、找队友和服务状态的 WCAG 自动规则。 |

- [x] 运行 npm ci、ESLint、Prettier、vue-tsc、Vite 生产构建与 npm audit。运行 cargo fmt、Clippy 全目标全特性拒绝警告、Rust Release 构建、cargo-audit。依赖审计未报告已知漏洞，Rust 锁文件扫描 277 项。
- [x] Compose 配置、actionlint、开发库连接与迁移、文档一致性检查通过。Release 缺少认证配置时拒绝启动，隔离配置下就绪、OpenAPI 比对、日志检查和 SIGTERM 退出通过。
- [x] 初轮发现请求类型收窄不完整及多标签测试误用 Playwright 单页上下文。改用请求体判别写操作，使用显式浏览器上下文再开同源标签。修复后重新执行相关检查。

## 验收边界与后续事项

- [ ] 自动规则验证了部分读屏语义，尚未用真实读屏软件、真机或 Safari 试用。浏览器故障测试通过拦截请求注入中断和 403，正常账号路径走实际后端。
- [ ] 真实 QQ 头像外呼默认关闭。正式 SMTP、生产反向代理和 2 核 2 GB 压测未执行。未进行生产部署。
- [ ] 下一阶段接入真实协会资料、活动时间窗口、报名链接和入会渠道。其余风险见[待办](TODO.md)。

---

## 阶段 3 历史记录

版本 0.3.0，提交 7739e37 在 Ubuntu 与 Windows 通过 CI，负责人已指示进入阶段 4。

## 交付内容

- [x] 页面、标签、邮件、项目文档及 OpenAPI 标题统一为“计算机协会”，保留现有仓库和数据库内部标识。
- [x] backend/src/auth 接入数字 QQ 邮箱、邮箱验证码、密码登录与重置、会话、资料修改、角色与资源校验、限流及 CSRF 防护。access.rs 仅预留在校资格接口。
- [x] [0003 迁移](DATABASE.md) 新增用户、验证码、会话和头像缓存，升级后合计五张应用表。用唯一约束和同事务条件更新防止验证码重复消费及并发注册。增加定时清理，禁止有账号或验证码时回退该迁移。
- [x] frontend/src/pages/AccountPage.vue、src/lib/account.ts 接入登录、注册、找回、个人资料和授权撤回。服务检查保留在 /dev。新增原创终端插图，已实测手机、平板及桌面。
- [x] 开发 Compose 加入 Mailpit，浏览器验收使用临时库与实际 SMTP 收件。更新 [OpenAPI 契约](openapi.json)、CI、设计和运维文档。

## 实际验证

在 Linux 本地完成 **53 项不同的自动化测试**。实库命令会复跑部分单测，以下已去重。远端结果以 GitHub Actions 对应提交为准。

| 组合 | 结果 | 覆盖范围 |
|---|---|---|
| Rust 单元、HTTP 与契约 | 16 通过 | 配置、权限、来源与 Cookie、输入校验、限流、图片安全、探针与错误、日志脱敏、12 个操作的契约。 |
| PostgreSQL | 12 通过 | 11 项数据库集成用例和 1 项头像实库用例。涵盖升级回退、审计、并发注册、验证码过期与重放、CSRF、封禁、会话过期、全端撤权、旧头像失效。 |
| Vue 单元与组件 | 14 通过 | 资料白名单、站内回跳、邮箱昵称、头像路径、开发检查及异常状态。 |
| Playwright | 11 通过 | 375、768、1440 px 布局、匿名回跳、跨源拒绝、SMTP 收信、60 秒真实冷却、资料更新、密码找回、旧会话失效与退出、检查页回归。 |

- [x] npm ci、ESLint、Prettier、vue-tsc、Vite 构建及 npm audit 通过。Rust fmt、全特性全目标 Clippy 拒绝警告、测试、Release 构建和契约逐字节比对通过。cargo-audit 扫描 277 个锁定依赖，未报告已知漏洞。Compose 与 actionlint 校验通过。
- [x] Release 连接本地开发库重复执行迁移，缺少认证配置时拒绝启动。使用隔离配置启动后，数据库就绪、契约返回、日志检查和 SIGTERM 退出通过。该检查未向外发信。

## 验收与边界

- [x] 负责人指示进入阶段 4。业务数据与群聊按[计划](DEVELOPMENT.md)接入。
- [ ] 仅本机 Mailpit 验证收发。QQ 头像外呼默认关闭，已用本地生成图片及 PostgreSQL 验证同意、缓存、失效和撤权竞态。真实 SMTP 投递和 QQ 上游待具备授权条件后验证。
- [ ] 生产代理下需验证可信来源限流和校园共享出口误伤。未进行生产部署或 2 核 2 GB 压测。没有阻塞本阶段验收的已知问题。

---

## 阶段 2 历史记录

工程版本 0.2.0，原提交 d0aec43 已通过 Ubuntu 和 Windows CI。

## 交付范围

- [x] backend/src/config.rs 与 db.rs 提供配置校验、SQLx 连接池和独立迁移命令。按 2 核 2 GB 的设计初值，池从 0 起、上限默认 5、获取超时 2 秒，实际容量待压测。
- [x] [迁移 0001、0002](DATABASE.md) 创建 audit_events、仅追加保护、资源历史和请求编号索引。开发库核对两个版本都成功，审计表无测试记录。
- [x] access.rs 区分管理员与资源所有者。audit.rs 在调用方事务中记录重要操作。尚未实现账号与会话，也未开放业务写入。
- [x] telemetry.rs 和 error.rs 提供服务端请求编号、路由模板日志和安全错误体。新增存活、就绪和 [OpenAPI 契约](openapi.json)，保留版本接口。
- [x] frontend/src/pages/EnvironmentCheck.vue 独立展示版本与数据库状态。修复初次渲染曾短暂显示失败的问题，新增加载态和失败重试回归测试。
- [x] 通过 scripts/test-db.mjs 运行隔离实库测试。[CI](../.github/workflows/ci.yml) 增加数据库迁移与集成测试，保留 Ubuntu 与 Windows 构建矩阵。每次远端运行结果以 GitHub Actions 对应提交为准。

## 阶段 2 本地验证

Linux 环境使用 Node 24.22.3、Rust 1.101.0、PostgreSQL 17 和 Chromium。下表 31 项自动化测试全部通过，命令见[本地质量检查](../README.md)。手动联调与重复运行不重复计数。

| 检查 | 实际结果 |
|---|---|
| Rust 单元与 HTTP | 9 项通过。配置边界、权限、版本、404 / 405 / 503、请求编号防伪、敏感字段过滤、OpenAPI 一致性。 |
| PostgreSQL | 6 项通过。空库升级、重复与回退、含数据升级及回退保护、校验和漂移、审计约束、事务回滚、池耗尽与恢复。 |
| Vue | 10 项通过。响应结构、错误处理、首次加载、部分失败、请求编号与双击重试。 |
| Playwright | 6 项通过。375、768、1440 px 的开发代理和布局，版本中断重试，真实就绪与文档访问，就绪异常重试。 |
| 构建与质量 | cargo fmt、全目标全特性 Clippy 拒绝警告、Release 构建、契约导出逐字节比对通过。ESLint、Prettier、vue-tsc、Vite 构建通过。Compose 配置与 SQLx 连通检查通过。 |
| 依赖与工作流 | npm audit 未报告漏洞。cargo-audit 0.23.0 扫描锁文件的 221 个依赖，未报告已知漏洞。actionlint 通过。 |

### 故障与恢复实测

- 未迁移时 live 200、ready 503。重复执行 migrate 后 ready 200。Release 无环境变量 DATABASE_URL 时拒绝启动，显式指定本地开发库后启动正常。
- Vite preview 和 Rust Release 联调，检查 375、390、768、1440 px 无横向溢出。停掉本地 PostgreSQL 后，ready 返回 503，live、version 和 openapi.json 仍为 200。手机页面显示的请求编号与 HTTP 头和后端日志一致。恢复容器后原进程恢复就绪，重试清除错误编号。
- 核对请求日志，测试用的认证头、查询、Cookie 标记及开发口令未出现。SIGTERM 退出成功。

### 验证中修复的问题

- 首轮 Windows CI 的日志脱敏测试出现空日志，Linux 以 4 个线程并发运行原 HTTP 用例也可复现。日志订阅器原先只绑定单个测试线程，其他路由用例会同时触发相同的 tracing 记录点。
- 将日志采集测试移入独立集成测试进程，在处理请求前安装进程级订阅器。保留日志字段、编号、路由模板及敏感值排除断言。修复后以 4 个并发进程重复运行 HTTP 和日志测试各 300 次，600 个进程全部通过。普通后端套件与实库测试复验通过，未改变服务运行逻辑。

## 验收与遗留事项

- [x] 阶段 3 账号与权限的交付记录见上方历史记录。
- [ ] 后续为审计引用补充实体校验，分离部署角色与运行角色。触发器无法约束 PostgreSQL 超级用户。就绪检查覆盖迁移账本和审计表存在性，无法检测所有手工结构变更。
- [ ] 未部署生产环境，未构建生产镜像或在 2 核 2 GB 上压测。相关验证按[阶段计划](DEVELOPMENT.md)进行。当前无阻塞验收的问题。

---

## 阶段 1 历史记录

### 交付范围

- [x] 采纳 Q1–Q8，复核 16 份项目文档的本地引用、决策覆盖、旧条款、协议 JSON 示例和阶段顺序。补齐成员期间、并发审批、状态、权限、举报及证据留存、WS 撤权和 2 核 2 GB 评估方案。
- [x] frontend 以 Vue 3、Router、Pinia、严格 TypeScript、Vite、Tailwind 和 shadcn-vue Button 提供开发检查和失败重试。接口走同源代理。
- [x] backend 建立 Axum 版本端点、启动参数校验、结构化启动日志、utoipa 契约验证、SQLx 开发检查。WS 编译特性已验证，未注册聊天路由。
- [x] compose.yaml、.env.example、scripts 提供回环绑定的 PostgreSQL 17、命名卷、健康检查及随机口令初始化。未创建业务表、未应用迁移。版本端点不依赖数据库。
- [x] 提交 npm 与 Cargo 锁文件、Git 忽略规则、Linux / Windows CI 矩阵和 [本地运行说明](../README.md)。

### 实测结果

当时的本地环境为 Linux，使用 Node 24.22.3、npm 11.19.1、Rust 1.101.0、Compose 2.40.3、PostgreSQL 17.12 和 Chromium 156。初次构建后从干净 Git 克隆重跑，重新执行 npm ci，复用 Cargo 编译缓存。以下为本地实测，没有把远端 CI 或业务验收计入。

| 检查 | 结果及范围 |
|---|---|
| Vue | ESLint 零警告，Prettier、严格 vue-tsc 和 Vite build 通过。Vitest 2 文件共 8 项通过，含无效响应、错误状态、组件失败和双击重试。 |
| Rust | cargo fmt --check、Clippy 全目标拒绝警告、cargo test --locked --all-targets、Release 构建通过。3 项测试覆盖地址校验、版本与 OpenAPI 一致、未知路由及非法方法。 |
| 浏览器 | 4 项 Playwright 通过。375、768、1440 px 无横向溢出，开发代理返回真实版本，单次中断后重试成功。另以 Vite preview 加 Rust Release 检查桌面与手机截图。 |
| 数据库 | Compose 校验通过，真实容器健康，重建容器前后 pg_control_system 集群标识相同。SQLx 查询验证库名和参数绑定。未测试业务记录持久化。 |
| 供应链 | npm audit 全树 0 项，cargo-audit 0.23.0 对锁文件扫描未报告已知漏洞。actionlint 1.7.12 静态校验通过。 |
| 本地配置 | 连续运行初始化脚本保留已有 .env。Git 忽略本机秘密、构建和测试产物。 |

### GitHub Actions 验证

阶段 1 工程提交 `9b5a874` 的 GitHub Actions 运行 `52090234868` 由推送触发，两项任务均成功。

| 运行环境 | 通过的检查 |
|---|---|
| Ubuntu 与 Windows | npm 安装、ESLint、Prettier、8 项 Vitest、类型检查、前端构建和 npm 审计，Rust 格式、Clippy、3 项 Rust 测试和 Release 构建。 |
| 仅 Ubuntu | RustSec 审计、Compose 配置和 PostgreSQL 启动、SQLx 连接与参数绑定、4 项 Chromium 浏览器测试。 |

Windows 任务没有运行 Docker 数据库及浏览器测试。两个环境的重复用例仅计一次，共 15 项自动化测试。

### 修复与限制

- TypeScript 最新主版本超出当前 lint 依赖支持范围，选用兼容的 6.0.3。图标包改用维护中的 @lucide/vue。初次审计发现测试辅助库间接引入 5 个中危项，改用 Vue 原生挂载和 jsdom，组件测试保留，复查通过。
- [x] 本地复查发现上一次 Playwright 退出后留下 Vite 锁。改为向两个开发进程发送 SIGINT 并等待清理。Linux 连续两轮各 4 项通过，两轮结束均无残余 Vite 锁文件。前端格式、类型、静态检查和构建复验通过。
- [x] GitHub 仓库授权已生效，初次推送遇到的 403 已解决。已核对私有仓库 bgllj/campus-platform 的 main 分支、提交编号和文件树。
- 阶段 1 不包含生产部署、压力测试或容量结论。阶段 2 的后续实现见上方历史记录。
