# 计算机协会校园服务平台

**阶段 0 · 需求与架构评审中**

从校园群链接出发，学生可以了解协会和报名方式、找到仍缺人的队伍、查看经过核对的工具。当前仓库只含需求和设计文档。暂无业务代码、运行服务、数据库迁移或部署配置。

**第一步**　阅读 [一期评审报告与 8 项确认单](docs/REVIEW.md)，核对访问范围、身份、审核、组队、工具、反馈和活动规则。负责人确认后再进入阶段 1。

## 阅读导航

| 目标 | 文档 |
|---|---|
| 核对原始范围 | [未经修改的 PRD V0.3](PRD.md) · [阶段 0 评审](docs/REVIEW.md) |
| 理解工程结构 | [架构与依赖方向](docs/ARCHITECTURE.md) · [技术决策](docs/DECISIONS.md) |
| 评审实现细节 | [数据库](docs/DATABASE.md) · [API](docs/API.md) · [身份与安全](docs/SECURITY.md) · [页面与视觉](docs/UI_DESIGN.md) |
| 核对成本及测试 | [部署与测量](docs/DEPLOYMENT.md) · [计划和 18 条验收追踪](docs/DEVELOPMENT.md) |
| 接手项目 | [协作规则](AGENTS.md) · [进度](docs/PROGRESS.md) · [待办](docs/TODO.md) · [变更记录](CHANGELOG.md) |

## 本地验收

直接用 Markdown 阅读器打开本文件。解压版无需 Git、Node、Rust 或数据库。PowerShell 在项目根目录运行以下命令。

```powershell
Get-FileHash .\PRD.md -Algorithm SHA256
Get-ChildItem .\docs\*.md | Select-Object Name, Length
Get-Content -Encoding UTF8 .\docs\REVIEW.md
```

Linux 对应命令为 `sha256sum PRD.md`、`ls docs/*.md`、`cat docs/REVIEW.md`。原稿 SHA-256 为 `3eb231ae46872998c4535bdfb93ad370b723773b10b5cf4c638d9989516d2bed`。按确认单核对关键选择，在开发计划中查验 18 条原始验收项是否都有对应测试。
