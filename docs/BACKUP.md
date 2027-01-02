# 备份与新库恢复

服务器经批准后 `sudo -i`。备份是敏感数据，使用加密磁盘和独立访问控制，不能放在静态目录。禁止在开发机处理生产副本。目标建议每天一次，单次成功间隔 24h 代表最多可能丢失约一天写入，不承诺恢复时间。要求更短窗口须另评估 WAL 归档。每次变更前额外备份。

```bash
cd /opt/campus
archive=$(bash deploy/backup.sh) && echo "$archive"
(cd deploy/private/backups && sha256sum -c "$(basename "$archive").sha256")
printf '%s\n' '15 2 * * * root cd /opt/campus && /usr/bin/flock -n /run/lock/campus-backup /bin/bash deploy/backup.sh' >/etc/cron.d/campus-backup
chmod 644 /etc/cron.d/campus-backup
systemctl is-active cron
```

使用服务器本地时间，确保值班告警能收到任务失败和超过 26 小时无新备份的通知。脚本先完整解读自定义格式，再生成 SHA256，成功后仅淘汰指定目录中满 14 天的 campus 归档及校验文件。禁止同时更新。摘要检查传输差错，不代替来源认证和试恢复。

**异地**：在隔离管理机生成 age 密钥，只把公钥部署到服务器；保管私钥的两位负责人不能只依赖该服务器。经授权安装 age，核验备份机 SSH 指纹，使用只允许写入的独立账号。在同一个 root 终端操作，正式接入后把此步骤加入定时任务并监控返回值。远端独立设置 30 天过期与防篡改策略，按协会批准的保留期调整。

```bash
cd /opt/campus
set -o pipefail
read -rp '接收公钥 age1...: ' recipient
read -rp '异地账号@主机:目录/ : ' dest
name=$(basename "${archive:?先运行手动备份}")
tar -C deploy/private/backups -cf - "$name" "$name.sha256" | age -r "$recipient" -o "deploy/private/$name.tar.age" && scp "deploy/private/$name.tar.age" "$dest"
```

密钥库单独存储配置版本、AUTH_SECRET、CHAT_EVIDENCE_KEY 和对应备份时间范围。不可将私钥和数据库放入同一归档。异地接收确认后按策略清退本地加密中转件。灾备先在受控隔离机验证来源，使用 `age -d -i 私钥路径 -o 归档.tar 加密文件`，先列出归档检查只有预期两个文件，再解到受限目录。

**恢复**：使用相同 PostgreSQL 17 工具。先在隔离环境初始化好角色与 db（全新受控主机可按部署流程初始化但禁用外部流量、邮件）。把获批准的可信 dump 与同名 `.sha256` 置入受限目录。

```bash
cd /opt/campus
read -rp 'dump 路径: ' archive
target=restore_$(date -u +%Y%m%d%H%M%S)
bash deploy/restore.sh "$archive" "$target"
bash deploy/compose.sh exec -T db psql -U postgres -d "$target" -c 'SELECT count(*) FROM users; SELECT count(*) FROM audit_events;'
```

只创建新库，无覆盖参数，摘要错误、同名库或事务失败立即停止。失败时可能留下空库，保留排查，用新名字重试。检查 12 条迁移均成功、业务行数/抽样内容、外键与序列、审计、单案证据可解、三种账号权限、任免与免审记录；合成数据的 14 组对比（含组队与工具模块设置）见 `deploy/drill.sh`。恢复库默认不授予 ca_app 连接，绝不自动切换。实际灾备由负责人核定丢失窗口并另行授权：冻结写入并另存现场，撤销恢复副本旧会话和验证码，重跑到期清理，配对旧证据密钥，复核账号和审计，授权新库 CONNECT，维护窗口内把 api 和 migrate 的库名及运维脚本的目标一并切换，先内网验证再放流量。保留旧库只读待复核；不得直接覆盖或双写。
