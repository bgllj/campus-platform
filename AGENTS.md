# 计算机协会协作约定

始终用简体中文。开工先查 Git 状态，阅读 PRD.md、docs/REVIEW.md、docs/PROGRESS.md 和 docs/DECISIONS.md。Q1–Q8 已确认，以 V0.7 为准。对外名称统一为“计算机协会”。阶段 11 后的 0.12.0 组队扩展、0.13.0 工具模块管理和 0.14.0 角色管理等待负责人验收，禁止自动上线或开始二期。

- 角色见 backend/src/access.rs、roles.rs、迁移 0012 和 docs/SECURITY.md。后台通用检查用 require_admin，角色任免及本人免审用 require_super。禁止自动授权或批量发表旧稿。任免锁定目标、检查版本、撤销全部会话并审计，提交后通知连接。免审仅限本人，不能越过下架、案件回避和证据权限。生产指定首位负责人须独立授权并核对 UUID。测试只用合成账号。

- 生产候选见 deploy/、docs/DEPLOYMENT.md 与 docs/OPERATIONS.md。根 Compose 只开发，生产用独立项目、受限账号与卷。修改发布链须验证镜像、脚本、迁移、探针及新库恢复；绝不提交 deploy/private、环境文件或数据。

- 测量方法见 docs/CAPACITY.md，试用流程见 docs/TRIAL.md。测试脚本仅连接本地 Compose 的独立随机数据库，不指向共享业务库或生产。保留原始样本，区分单条查询时间、HTTP 延迟与浏览器首次加载。禁止从短测外推目标服务器容量。

- 目标是了解协会、站内组队与协作、发现已核验工具。访客可读公开内容，写操作须登录。数字 QQ 邮箱验证独立于学籍，不收集证件。禁止泄漏邮箱、QQ 号码或头像源地址。
- Q8 已扩展。后台每个活动可选站内表单、核验外链或无需报名。公开分享使用活动 UUID，站内报名须登录并同意用途。首份报名后锁定题目、方式和活动结束时间。管理员导出须审计且防公式注入，报名记录于活动结束 90 天后清理。禁止将答案写入日志或审计。以 backend/src/club、迁移 0004 和活动端到端回归为准。
- 会员及普通管理员招募先公开后审，重要修改原编号复审。工具先审后发布。缺额按总容量和有效成员计算。申请批准、成员和通知原子提交。停招不解散。一个队伍一个房间，撤权覆盖所有连接、历史和推送。管理员按案件访问最小证据。
- 组队分类与拼车见迁移 0009、0010 及 teams 下的 modules.rs、carpool.rs。分类代码固定，启停和排序须鉴权、版本校验与审计。停用不撤销成员或群聊权限。拼车出发即截止，每人一座。申请核对修订，已约定行程不可随意更改。
- 阶段 6 的组队逻辑见 backend/src/teams、迁移 0005 与 frontend/src/components/teams。变更单队数据先锁队伍再复核状态。使用成员期间 UUID 操作名册，禁止复用已结束的期间。房间、入队边界、通知已落库。阶段 7 的群聊逻辑见 backend/src/chat、迁移 0006 和 frontend/src/lib/chat.ts。消息落库后仅广播编号，内容投递逐帧复核当前成员期间及会话，历史及引用不跨期间。举报仅冻结单条证据，生产设置独立 CHAT_EVIDENCE_KEY。改协议同步 docs/WEBSOCKET.md 及多端实库回归。
- 工具模块管理见迁移 0011、module_settings.rs、tools/modules.rs 和 ModuleAdmin.vue。组队与工具各自存储，分类从 API 读取。停用屏蔽目录、首页、详情与外跳，保留上架决定和推荐位。删除须校验版本和所有工具关联。改动共享模块管理逻辑时回归两种分类和权限。
- 阶段 8 工具见 backend/src/tools、迁移 0007、frontend/src/components/tools 和 frontend/tests/e2e/tools.spec.ts。投稿与公开条目分离，所有发布都须人工核验，普通管理员不得自审。规范地址只用于查重，跳转按条目编号和版本再查上架状态。失效反馈冻结所见版本，禁止用旧反馈下架新版本。修改时同步测试首页、搜索、详情和旧跳转。
- 治理位于 backend/src/governance、迁移 0008 和 frontend/src/components/governance。举报来源与案件同事务写入，队列与写操作共用 can_handle 回避规则。只有当前经办人可传用途查阅单条消息，禁止日志或前端持久化证据。账号级禁言在持有用户共享锁后检查，封禁与会话撤销同事务，提交后通知所有连接。新发言入口复用 may_post。证据密钥仅停服轮换。
- 单仓库模块化单体。frontend 用 Vue 3 script setup、严格 TypeScript、Vite、Router、Pinia、Tailwind CSS 和 shadcn-vue。backend 用 Rust、Axum、Tokio、SQLx、Serde、tracing、utoipa。PostgreSQL 和 SQLx Migrations 管理数据。单实例 Axum WebSocket，无 Redis、消息队列。部署与 CI 分离。
- HTTP /api/v1，实时协议见 docs/WEBSOCKET.md。服务端负责权限、时间、输入、状态与并发。安全 Rust，错误传播，避免阻塞。前端区分加载、空、失败及权限状态，优先移动端。禁止日志泄密和伪造测试结果。
- frontend/src 放界面与请求逻辑，backend/src 放 HTTP、配置、数据和权限模块，backend/migrations 放迁移，scripts 放本地工具，deploy 放部署配置。详细设计见 docs/ARCHITECTURE.md。
- 根目录先确认未设置外部 DATABASE_URL，再运行 `node scripts/init-env.mjs`、`docker compose up -d --wait db mail`、`node scripts/check-db.mjs`、`cargo run --locked --manifest-path backend/Cargo.toml -- migrate`。实库测试用 `node scripts/test-db.mjs`。frontend 执行 npm ci、npm run dev、npm run lint、npm run format:check、npm test、npm run build、npm run test:e2e。backend 执行 cargo run --locked、cargo fmt --check、cargo clippy --locked --all-targets --all-features -- -D warnings、cargo test --locked --all-targets、cargo build --release --locked。修改 HTTP 契约同步导出 docs/openapi.json。具体顺序见 README.md。每阶段按 docs/DEVELOPMENT.md 执行相关检查，更新 PROGRESS、TODO、CHANGELOG 和受影响设计，重大选择写 DECISIONS。汇报改动、迁移、验证与遗留风险。
- 认证使用 backend/src/auth 下的服务端会话和角色。调试使用 Mailpit，默认不外呼 QQ。开发与生产的密钥、邮件和 Cookie 配置见 README.md。禁止将验证码、会话、邮箱或头像源地址放入日志和前端持久存储。
- 主导航保持“首页 / 找队友 / 找工具”。复用 styles.css 设计变量和 components/ui 组件。新页面在 router.ts 声明标题与访问范围，登录回跳按需扩展 lib/account.ts 的白名单。用真实 API、受限返回路径和可访问名称，保留键盘、手机与无障碍回归。入口尚未开放时明确说明，不显示虚构业务数据。
- 使用 Conventional Commits，保留用户修改。禁止提交秘密、构建产物和未经授权数据。不得重写已应用迁移、强推或改共享历史。生产操作、付费、域名及不可逆变更单独授权。
