# 计算机协会校园服务平台

面向校园的协会展示、站内组队协作和工具分享。当前基线 [PRD V0.4](PRD.md)，Q1–Q8 已确认。阶段 1 结束等待验收。

## 文档导航

- [需求复核](docs/REVIEW.md) · [技术决策](docs/DECISIONS.md) · [系统架构](docs/ARCHITECTURE.md)
- [数据与状态](docs/DATABASE.md) · [HTTP](docs/API.md) · [WebSocket](docs/WEBSOCKET.md) · [权限安全](docs/SECURITY.md)
- [页面规范](docs/UI_DESIGN.md) · [部署计划](docs/DEPLOYMENT.md) · [开发与验收](docs/DEVELOPMENT.md)
- [进度](docs/PROGRESS.md) · [待办](docs/TODO.md) · [变更](CHANGELOG.md) · [协作约定](AGENTS.md)

## 运行阶段 1

本阶段交付开发环境检查页、Axum 版本接口、独立 SQLx 连通检查和 CI。页面只验证同源开发代理，不显示虚构业务数据。账号、业务表、队伍和群聊尚未实现。实际测试与限制见 [阶段报告](docs/PROGRESS.md)。

### 环境

- 安装 Git、Node.js 24 LTS（推荐 24.22.3，npm 11）、Rust stable（实测 1.101.0，使用 rustup 并启用 rustfmt 和 clippy）、Docker Engine 或使用 Linux 容器的 Docker Desktop、Compose v2。Windows 使用 PowerShell 7 及 MSVC C++ 构建工具。Linux 需 C 编译器和链接器。
- 解压或进入项目根目录。以下命令在 PowerShell 7 和 Bash 使用相同形式。第一次运行会自动生成本机随机数据库口令，已有 .env 保持不变。无需输入生产密钥。

```powershell
node scripts/init-env.mjs
docker compose config --quiet
docker compose up -d --wait db
node scripts/check-db.mjs
cd frontend
npm ci
cd ..
```

看到 SQLx connectivity and parameter binding OK 表示已通过本地 127.0.0.1:5433 连接 campus_dev。开发密码只保存在未跟踪的 .env。不要把开发库或其初始化角色用于生产。修改 DB_PORT 后重建容器使端口生效。现有数据卷的数据库密码不会随 .env 自动改变。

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

浏览器访问 http://127.0.0.1:5173/ ，应看到“前后端已连通”和后端版本。停止后端并点击“重新检查”应提示失败，再次启动后重试应恢复。API 默认监听 127.0.0.1:3100，可用进程变量 API_BIND 更改，更改后需同步 Vite 代理和测试地址。开发数据库用 `docker compose stop db` 停止，保留数据卷。

### 本地质量检查

先停止手动启动的前后端，确保 3100 和 5173 端口空闲。Playwright 自动启动两端。首次执行需安装 Chromium，已有兼容浏览器可设置 CHROMIUM_PATH 指向其可执行文件。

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
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
cd ..
```

后端依赖另用 cargo-audit 检查 Cargo.lock，CI 固定工具包及校验值。GitHub Actions 在 Ubuntu 与 Windows 执行构建和单元检查，在 Ubuntu 额外执行 PostgreSQL、RustSec 与浏览器验证。工作流未包含生产发布。

## 依赖兼容性

| 分组 | 锁定并验证的版本与用途 |
|---|---|
| 前端 | Vue 3.5.48、Router 5.7.7、Pinia 3.0.4、Vite 8.4.6、Tailwind 4.3.5。严格 TypeScript 6.0.3 满足当前 typescript-eslint 小于 6.1 的约束。 |
| 组件 | shadcn-vue 官方 new-york-v4 Button 源码及 MIT 许可在 src/components/ui/button。使用 Reka UI 原语、CVA 变体、clsx 与 tailwind-merge 类名合并、@lucide/vue 图标。 |
| 验证 | Vitest 5.1.2、Vue 原生挂载与 jsdom 检查组件，Playwright 1.66.1 验证浏览器代理。移除带风险的间接依赖来源，保留组件回归用例。 |
| 后端 | Axum 0.8.9 启用 ws 特性，Tokio 1.55.0、Serde 1.0.230、tracing 0.1.45、utoipa 6.0.0。SQLx 0.9.1 本阶段只用于独立开发检查，最低 Rust 1.94。tower 和 serde_json 用于路由与契约测试。 |
| 数据库 | postgres:17-alpine 限定主版本，实测 17.12。开发使用本地命名卷。生产镜像摘要、最小权限和迁移策略在后续阶段落地。 |

npm 与 Cargo 分别提交 package-lock.json、Cargo.lock。变更前核对最低运行时、peer 依赖和安全公告，变更后运行完整检查。
