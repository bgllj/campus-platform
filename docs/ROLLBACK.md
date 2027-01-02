# 发布更新与回滚

**0.14.0 的迁移账本止于 0012。** 0.13.0 止于 0011。存在超级管理员或免审历史时 0012 的旧约束会拒绝回退。禁止删除审计、改写审批状态或批量降权以绕过检查。 0.12.0 仅识别到 0010。0.11.0 仅识别 0001–0008，禁止对已升级的库直接切换旧镜像。升级前停写、保存备份并复验。若须回到旧版，保留当前库，单独恢复升级前备份，核对期间新增数据并取得恢复授权。新增分类、已修改的模块或历史行程都会阻止相应 down。

生产仅限授权维护窗口。在构建机按[教程](DEPLOYMENT.md)构建下一版本并归档，记录代码 SHA、镜像 ID、配置及 SQLx 版本。审核新版本部署脚本差异；本流程只适用于部署结构兼容、口令与证书未变的版本。保留旧版文件和镜像，不覆盖 `.env.production` 和 `deploy/private`，不要执行清卷或镜像清理命令。升级期间暂停写入、安排停机公告和人工恢复。服务器 `sudo -i` 后：

```bash
cd /opt/campus
bash deploy/healthcheck.sh
old=$(sed -n 's/^RELEASE=//p' .env.production)
read -rp '已验证摘要的新版镜像包绝对路径: ' images
docker load -i "$images"
read -rp '新版本标签（不带 v）: ' next
bash deploy/update.sh "$next"
bash deploy/healthcheck.sh
```

确认版本、首页、登录、报名导出、旧记录、WS 及日志再恢复入口。update 要求本地镜像齐全，迁移前备份，健康后更新配置。失败不表示未切换：对照 `bash deploy/compose.sh ps`、镜像 ID 和 `deploy/private/previous`。迁移失败检查连接、权限、锁、空间和 `_sqlx_migrations`；不得编辑历史迁移、强行修改校验值或自动执行 down。先修复，再复核是否能安全续跑。

**仅旧版兼容现有表与迁移账本时**，确认回退目标和备份，同一终端执行：

```bash
cd /opt/campus
bash deploy/rollback.sh "${old:?请先核实旧版标签}" --schema-compatible
bash deploy/healthcheck.sh
```

回退重新备份，只换应用，不降级数据。0.10.0 没有本套镜像及探针，不能仅凭同为 0008 就直接套用。若账本不兼容、数据库异常或写入不可丢失，保持维护模式，优先前向修复，必要时按[恢复手册](BACKUP.md)新库重建并审批切换。PostgreSQL 17 小版本先做快照及新库恢复验证；大版本用新卷及对应工具做逻辑导入与兼容测试，禁止新大版本直接挂旧数据目录；回退保留旧实例、旧卷和新增数据对账方案。
