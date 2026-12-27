# 校园服务平台协作约定

用简体中文沟通。先读 PRD.md、docs/REVIEW.md、docs/PROGRESS.md 和 docs/DECISIONS.md，检查 Git 状态，保留已有改动。目标是同学能从群链接了解协会、找到队伍、找到工具。当前处于阶段 0 评审，负责人确认后再开始正式开发。Q1–Q8 选项须以最终答复为准。

## 工程边界

- 单仓库。frontend 为 Vue 3 Composition API、script setup、严格 TypeScript、Vite、Router、Pinia、Tailwind CSS 和 shadcn-vue。backend 为 Rust、Axum、Tokio、Serde、SQLx、tracing、utoipa。PostgreSQL 与 SQLx Migrations 管理数据。deploy、scripts、.github/workflows 分别放部署、辅助命令和 CI。
- 领域模块化单体，按 docs/ARCHITECTURE.md 划分。保持 /api/v1、统一错误和请求 ID。权限、时钟、状态与资源归属由服务端控制。所有写入校验，关键写用事务、版本和约束。不得重写已应用迁移。
- 前端局部状态留在组件，共享会话交 Pinia。移动优先，区分加载、空、错误和无权。后端安全 Rust，传播错误，禁止在业务路径随意 unwrap、阻塞异步线程或泄露内部异常。
- 核心栈或需求调整先确认。禁止无依据增加基础设施、提交真实凭据、日志记录敏感内容、使用未授权数据、覆盖用户修改、强推和改写共享历史。生产操作、域名、付费和不可逆变更单独授权。

## 命令与完成标准

当前可运行 `git status --short`、`git diff --check` 和 README 文档验收命令。以下命令是后续工程目标，阶段 1 实测后更新。

- frontend 下拟用 npm ci、npm run dev、npm run lint、npm run format:check、npm run typecheck、npm run test、npm run test:e2e、npm run build。
- backend 下拟用 cargo run --locked、cargo fmt --check、cargo clippy --locked --all-targets -- -D warnings、cargo test --locked、cargo build --release --locked。接入数据库后验证空库和升级迁移。
- 根目录拟用 docker compose config --quiet、docker compose build。开发、部署、故障恢复详见 docs/DEPLOYMENT.md。

按 docs/DEVELOPMENT.md 逐项验收。功能交付须覆盖界面、API、真实数据库、权限、异常与关键并发。执行受影响测试、构建、安全与回归检查，记录未测原因。不得用模拟结果代替真实验收。每阶段同步更新 PROGRESS、TODO、CHANGELOG 及相关设计，重大选择写入 DECISIONS。采用 Conventional Commits，按职责拆分。汇报阶段成果、主要文件、数据库变化、测试与风险、本地验收及下一目标。
