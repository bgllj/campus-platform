# 日常运维与本地演练

首次接手已部署的站点，请先看[上线和更新手册](operations-handoff/README.md)，其中包含离线运维面板和只读核查提示词。

## 值班操作

生产仅限获授权的管理员。服务器执行 `sudo -i` 后：

```bash
cd /opt/campus
bash deploy/healthcheck.sh
bash deploy/compose.sh logs --tail 60 api web db
docker stats --no-stream
free -h
df -h / /var/lib/docker
docker system df
systemctl list-timers certbot.timer
ls -lt deploy/private/backups | head
```

- 每天：从外部验证 HTTPS、ready、版本，核对最新备份摘要、异地副本和告警。只传请求编号、时间、状态和脱敏摘要，不分享日志原件。每容器 json-file 上限约 10 MiB × 3，Nginx 不记访问明细。
- 每周：确认数据库卷、WAL、磁盘增长、证书期限、容器重启次数、审批积压、未结举报和清理任务。每月：隔离恢复、抽查密钥配对、权限、漏洞公告、系统更新和容量。至少两人能接班。
- 502：检查 api 是否运行，重建后等 5 秒 DNS 缓存再试。503：对比 live/ready 与迁移账本、数据库连接数和锁；检查存储。429：检查共享校园出口与请求频率，勿信外部 IP 头。403：检查域名、HTTPS、客户端时间和 Origin，重新登录。WS 失败：检查 101、campus.v1、首帧、心跳和清退，不记录报文。邮件失败：确认 465 出站、授权码、发件许可、限频及垃圾箱，不切到 Mailpit。
- 容器进程退出可自动重启，只有 unhealthy 不会触发重启。先留脱敏证据再执行 `bash deploy/compose.sh restart api`，复查健康。证书失败查 DNS、80、webroot、容器读取权限，修复后 `bash deploy/cert.sh`。不要禁用证书验证。
- 资源告急：磁盘 80% 或可用内存持续低于 300 MiB 先告警，暂停导出、压测和并发运维，检查 OOM 与长事务，移走已验证的归档，扩容磁盘或内存。不要盲目扩大 5 条连接池、清卷或删除 WAL。更新见[回滚与发布](ROLLBACK.md)。

## 全新本地 Linux 检出，禁止在生产目录执行

独立 Docker 引擎，未设置 DOCKER_HOST、DATABASE_URL；确保 8080、8443 和指定网段空闲。使用临时证书、不可投递的发信域和专用空卷。若已有测试卷，换独立引擎，不清理用户数据。

```bash
cd "$(git rev-parse --show-toplevel)"
export CA_PROJECT=ca11lab CA_POOL_TIMING=1
bash deploy/build.sh
bash deploy/smoke.sh
python3 -m venv /tmp/campus-stage11-venv
source /tmp/campus-stage11-venv/bin/activate
pip install aiohttp==3.14.5 psutil==7.2.2 argon2-cffi==25.1.0
python deploy/lab.py seed
python deploy/lab.py
bash deploy/drill.sh
bash deploy/compose.sh stop
```

脚本只连本地回环，需 Python 3.11+。另开终端 `docker stats ca11lab-api-1 ca11lab-db-1 ca11lab-web-1`。seed 仅首次运行；复测会刷新两个合成账号的密码哈希和一个测试工具地址。禁止将样本库、临时 TLS 材料或测试配置转作生产。停止后保留卷；不运行 down -v。
