# 计算机协会

面向校园的协会展示、站内组队协作和工具分享。当前基线 [PRD V0.7](PRD.md)。0.14.0 包含组队模块、拼车、工具模块和超级管理员。升级不会自动授予新权限。

**交付入口**：[新手部署](docs/DEPLOYMENT.md) · [运维与隔离复跑](docs/OPERATIONS.md) · [备份恢复](docs/BACKUP.md) · [版本回滚](docs/ROLLBACK.md) · [一期最终清单](docs/ACCEPTANCE.md)。根目录 Compose 仅用于开发。

## 文档导航

- [需求复核](docs/REVIEW.md) · [技术决策](docs/DECISIONS.md) · [系统架构](docs/ARCHITECTURE.md)
- [数据与状态](docs/DATABASE.md) · [HTTP](docs/API.md) · [WebSocket](docs/WEBSOCKET.md) · [权限安全](docs/SECURITY.md)
- [页面规范](docs/UI_DESIGN.md) · [部署教程](docs/DEPLOYMENT.md) · [开发与验收](docs/DEVELOPMENT.md)
- [进度](docs/PROGRESS.md) · [待办](docs/TODO.md) · [变更](CHANGELOG.md) · [协作约定](AGENTS.md)
- [实测与复跑说明](docs/CAPACITY.md) · [试用任务与核对表](docs/TRIAL.md)

## 体验拼车和模块管理

- 打开“找队友 → 校园拼车”筛选行程，登录后发起拼车或申请同行。队长在队伍详情审批，成员通过队伍群聊商定集合点。
- 管理员从个人资料或组队审核进入“组队模块管理”，在 `/admin/team-modules` 新增、修改、排序或启停分类。新增分类使用通用招募表单。验收步骤见[清单](docs/ACCEPTANCE.md)。
- 管理员在「找工具 → 工具模块管理」或个人资料进入 `/admin/tool-modules`。添加、改名、排序或启停分类，编辑空分类时可删除。收录工具时选择已启用分类。
- 先备份并验证恢复。从 0.13.0 升级需迁移 0012，从 0.12.0 升级还需 0011，从 0.11.0 升级还需 0009、0010。同步当前版本的运行角色授权和前后端。详见[回滚边界](docs/ROLLBACK.md)。

## 管理员与免审发布

首位负责人按[部署说明](docs/DEPLOYMENT.md)核对个人资料中的账号编号，单独授权。之后从「个人资料 → 用户与权限」搜索用户、设置角色并查阅任免记录。角色变更后需重新登录。超级管理员可在「推荐工具」核验并发布，在「我的投稿」及本人招募详情逐条处理旧稿。下架和举报继续由无关联管理员处理。

## 本地运行 0.14.0

根路径已开放公共首页布局。登录、注册、找回和个人资料接入真实账号服务。已开放找队友、申请审批、公开讨论、站内通知和组队审核。队伍群聊和工具目录已开放。支持协会资料维护、活动发布、站内表单与外链报名、管理员 CSV 导出。系统检查见 `/dev`。接口见 [OpenAPI 契约](docs/openapi.json)。实际测试与限制见 [阶段报告](docs/PROGRESS.md)。

### 环境

- 安装 Git、Node.js 24 LTS（推荐 24.22.3，npm 11）、Rust stable（实测 1.101.0，使用 rustup 并启用 rustfmt 和 clippy）、Docker Engine 或使用 Linux 容器的 Docker Desktop、Compose v2。Windows 使用 PowerShell 7 及 MSVC C++ 构建工具。Linux 需 C 编译器和链接器。
- 解压或进入项目根目录。以下命令在 PowerShell 7 和 Bash 使用相同形式。先确认终端和项目 .env 未设置其他环境的 DATABASE_URL，避免将本地迁移指向其他库。第一次运行会生成本机随机数据库口令和认证密钥。已有 .env 只会补充缺失的 AUTH_SECRET，保留已有配置。无需输入生产密钥。

```powershell
node scripts/init-env.mjs
docker compose config --quiet
docker compose up -d --wait db mail
node scripts/check-db.mjs
cargo run --locked --manifest-path backend/Cargo.toml -- migrate
cd frontend
npm ci
cd ..
```

看到 SQLx connectivity and parameter binding OK 表示已通过本地 127.0.0.1:5433 连接 campus_dev。开发密码只保存在未跟踪的 .env。不要把开发库或其初始化角色用于生产。修改 DB_PORT 后重建容器使端口生效。现有数据卷的数据库密码不会随 .env 自动改变。

迁移命令读入编译时嵌入的 SQL，成功时输出 `database migrations verified`，可以重复执行。服务启动时只创建连接池，未迁移也能启动，就绪检查会失败。

| 配置 | 开发环境行为 |
|---|---|
| API_BIND | 默认 127.0.0.1:3100。更改后须同步 Vite 代理和 Playwright 地址。 |
| DB_POOL_MAX | 默认 5，允许 1–32。 |
| DB_PORT、POSTGRES_PASSWORD | 默认端口 5433，口令由初始化脚本生成。仅调试版可用这组配置连接本地 campus_dev。 |
| DATABASE_URL | 指向具体 PostgreSQL 数据库，优先于本地组合。常规开发留空时须省略整行。Release 版的 serve 和 migrate 必须由进程环境注入。 |
| CHAT_EVIDENCE_KEY | 仅调试可省略，使用本机认证密钥按独立用途派生。Release 服务必须注入与 AUTH_SECRET 不同的 32 字节随机密钥，编码为 64 位十六进制。见[部署说明](docs/DEPLOYMENT.md)。 |
| AUTH_SECRET | 初始化脚本生成独立随机密钥，32 字节编码为 64 位十六进制。已有配置若含空值，须改为有效随机密钥。 |
| PUBLIC_ORIGIN | 默认 http://127.0.0.1:5173 ，须与浏览器来源一致，末尾不带斜杠。 |
| QQ_AVATAR_ENABLED | 默认 false，使用站内默认图。设置 true 并经用户明确同意后，服务端才会请求 QQ。真实接入前确认服务条款和隐私告知。 |

调试版读取项目根目录 .env，进程同名变量优先。邮件固定投到本机 1025 端口的 Mailpit，只用虚构数据。Release 忽略 .env，启动另需 HTTPS 来源、独立密钥和 SMTP 凭据，见[部署说明](docs/DEPLOYMENT.md)。

### 浏览器验收

在根目录的第一个终端运行后端。

```powershell
cd backend
cargo run --locked
```

第二个终端从根目录运行前端。

```powershell
cd frontend
npm run dev
```

1. 访问 http://127.0.0.1:5173/ ，匿名查看首页、找队友、找工具。用键盘激活“加入协会”，确认焦点移动至入会说明。窄屏检查底部导航。刷新 /teams 并点击“注册”，填写虚构的数字 QQ 邮箱。打开 http://127.0.0.1:8025/ 收取本地测试验证码。用 6 位验证码、昵称和 12 至 128 位密码完成注册。
2. 登录后应返回 /teams，点右上角个人资料，刷新 /me 并确认昵称和邮箱验证状态。编辑昵称，开关头像授权并保存。调试环境默认不外呼 QQ，无法获取时显示默认图。
3. 在另一浏览器或隐私窗口找回密码。同邮箱跨用途发送须间隔 60 秒。密码重置后原窗口刷新应回到登录页，旧密码失效，新密码可登录。退出后访问 /me 应回到登录页。
4. 退出后直接访问 /notifications，登录后应回到通知页。开两个标签页进入 /me，退出后切回另一标签，确认私有内容被清除。
5. 从“服务状态”进入 /dev，确认后端版本和数据库就绪。打开“查看 OpenAPI 文档”应看到 83 条路径、96 个操作。

### 本地体验反馈治理

1. 普通用户从个人资料进入 /me/reports 提交“反馈异常”。在招募和评论的举报框可改选发布者账号，群消息使用单条举报。工具失效仍在工具详情提交。
2. 使用独立浏览器会话和无利益关联的本地管理员进入 /admin/reports。按[验收路径](docs/DEVELOPMENT.md)领取案件、核查、结案，在有效处罚页解除禁言，在审计记录页核对操作。
3. 账号封禁会注销所有会话并暂停该队长的招募。请使用隔离测试账号。外部工具、招募审核、协会管理均可从治理页进入。

### 本地体验工具分享

从 /tools 进入，空库默认没有已收录工具。普通用户在 /tools/new 推荐，另一个管理员在 /admin/tools 核验、退回或收录。选推荐位后可在首页查看。用户在详情反馈失效，管理员核查并处理，反馈人从 /me/tool-feedback 查看结果。使用本机测试账号，管理员设置沿用活动管理流程。分步验证见[开发计划](docs/DEVELOPMENT.md)。

### 本地体验组队

1. 使用独立窗口登录两个普通测试账号。队长进入 /teams/new，选择项目开发，填写 Qt 等技能，容量设 2，截止选未来，预览并发布。
2. 另一窗口从 /teams 搜索 qt，进入详情，发表评论，填写三项申请信息并提交。队长刷新详情，回复并置顶评论，再通过申请。
3. 申请人在 /notifications 查看并标记已读。回到队伍，核对满员，退出后重新搜索。队长主动关闭后列表隐藏，已有成员仍可从 /me/teams 查看。完整验收见[开发计划](docs/DEVELOPMENT.md)。
4. 使用与招募无关的第三个测试账号，按下文仅在独立开发库授予管理员角色。访问 /admin/teams，检查招募后审、举报处理与权限。管理员不因角色获得群聊访问权。

### 本地体验队伍群聊

1. 用两个独立浏览器会话分别登录队长与队员，在队长批准申请后，从队伍详情或顶部群聊入口进入 /messages。使用同源 Vite 代理，确保 /api/v1/ws 能完成 101 升级。
2. 互发文字并引用，切回列表核对未读，再断开重连。队长可编辑公告、禁言和移除队员。最后验证旧链接和另一标签页立即失效。详见[验收步骤](docs/DEVELOPMENT.md)。
3. 群消息限本次入队后 90 天滚动窗口内。举报只保存选中消息的加密证据，进度见 /me/reports。仅无关联经办人可提交用途，查阅被举报的一条消息。

### 本地体验活动报名

仅在自己的全新开发库中使用以下示例。普通注册默认是成员。先注册两个昵称不同的测试账号。登录测试管理员账号，通过浏览器网络面板查看本人 GET /api/v1/me 响应中的 data.id，替换命令里的 UUID。只改本人测试账号，刷新页面获取角色。禁止在共享库或生产环境照搬。

```powershell
docker compose exec -T db psql -U campus -d campus_dev -c "UPDATE users SET role='admin' WHERE public_id='替换为本人测试账号的 UUID' AND role='member';"
```

1. 到“个人资料 → 协会管理”维护首页与招新。新建活动，按北京时间填写活动和报名起止，选择站内表单。添加简答、单选或多选题，每行一个选项。勾选公开发布后保存，在活动列表点“分享填写链接”。回环地址仅本机可用。
2. 用隐私窗口打开链接，登录第二个账号，填写并同意用途，提交后刷新查看回执。管理员刷新列表，核对计数并导出 CSV。首份报名后固定题目、报名方式及活动结束时间。昵称可能重复，不能据此核验真实身份。仅用合成数据验收，使用完删除导出文件。
3. 另建活动选择外链，填写已核验的 HTTPS 地址。报名窗口外应隐藏外链。取消公开发布会使原活动地址暂时不可用。其他验收项见[测试方案](docs/DEVELOPMENT.md)。

### 本地故障演练

1. 保持两个开发服务运行，打开 /dev。
2. 只在独占的本地开发环境，从根目录运行 `docker compose stop db` 并点击“重新检查”。版本仍可见，就绪检查提示失败，复制请求编号可在后端 JSON 日志定位该请求。访问 `/api/v1/health/live` 仍返回 200，`/api/v1/health/ready` 返回 503。
3. 执行 `docker compose up -d --wait db` 后重试，应恢复就绪。停止后端再重试，应提示连接失败。使用 Ctrl+C 结束开发服务，停止数据库会保留数据卷。

### 本地质量检查

保持本地数据库和 Mailpit 运行，先停止手动启动的前后端，确保 3100 和 5173 端口空闲。Playwright 自动启动两端。首次执行需安装 Chromium，已有兼容浏览器可设置 CHROMIUM_PATH 指向其可执行文件。

```powershell
cd frontend
npm run lint
npm run format:check
npm run typecheck
npm test
npm run build
npm audit --audit-level=moderate
npx playwright install chromium
npm run test:e2e
cd ../backend
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
cd ..
node scripts/test-db.mjs
```

浏览器测试验证双账号发布与填写、回执和 CSV 下载，并覆盖主导航、键盘、减弱动效、axe 自动规则与网络故障恢复。浏览器测试脚本通过 Compose 创建随机命名的临时库，迁移后运行 Chromium，结束时只清理本次创建的库。验证码发到本机 Mailpit，强制禁用 QQ 外呼。测试包含真实 60 秒冷却时间。完全退出后可用 `docker compose stop db mail` 停止开发服务并保留数据库卷。

`node scripts/test-db.mjs` 只指向回环地址上的本地开发 PostgreSQL。SQLx 在 postgres 库登记测试元数据并按用例创建临时数据库，需要开发角色有建库权限。普通 cargo test 不开启 db-tests。不要把测试指向业务库。

后端依赖另用 cargo-audit 检查 Cargo.lock，CI 固定工具包及校验值。GitHub Actions 在 Ubuntu 与 Windows 执行构建和单元检查，在 Ubuntu 额外执行 PostgreSQL、RustSec 与浏览器验证。工作流未包含生产发布。

## 依赖兼容性

| 分组 | 锁定并验证的版本与用途 |
|---|---|
| 前端 | Vue 3.5.48、Router 5.7.7、Pinia 3.0.4、Vite 8.4.6、Tailwind 4.3.5。严格 TypeScript 6.0.3 满足当前 typescript-eslint 小于 6.1 的约束。 |
| 组件 | shadcn-vue 官方 new-york-v4 Button 源码及 MIT 许可在 src/components/ui/button。使用 Reka UI 原语、CVA 变体、clsx 与 tailwind-merge 类名合并、@lucide/vue 图标。 |
| 验证 | Vitest 5.1.2、Vue 原生挂载与 jsdom 检查组件，Playwright 1.66.1 验证浏览器代理。移除带风险的间接依赖来源，保留组件回归用例。 |
| 后端 | Axum 0.8.9 启用 ws 特性，Tokio 1.55.0、Serde 1.0.230、tracing 0.1.45、utoipa 6.0.0。SQLx 0.9.1 用于 PostgreSQL 连接池、迁移与实库测试，最低 Rust 1.94。uuid 生成请求编号，dotenvy 读取调试配置，serde_json 导出契约，tower 用于路由测试。 |
| 认证 | Argon2 0.6 哈希密码，ring 提供随机数、摘要和 HMAC，hex 编解码，unicode-normalization 规范化昵称。lettre 0.11 提供 SMTP，调试使用 Mailpit。reqwest 0.13、rustls 和 image 0.25 负责 HTTPS 拉取和受限图片解码重编码。 |
| 数据库 | postgres:17-alpine 限定主版本，实测 17.12。开发使用本地命名卷。生产镜像摘要和数据库角色分离在交付阶段验证。 |

npm 与 Cargo 分别提交 package-lock.json、Cargo.lock。变更前核对最低运行时、peer 依赖和安全公告，变更后运行完整检查。
