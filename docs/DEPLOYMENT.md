# 计算机协会 · 0.14.0 首次部署

**这是操作手册，不是上线通知。** 以下公网、证书、邮箱与生产命令仅供负责人批准后执行。若只想试用，直接看[隔离演练](OPERATIONS.md)，不要购买服务器或填写真实密钥。发布后参阅[日常运维](OPERATIONS.md)、[备份恢复](BACKUP.md)、[回滚](ROLLBACK.md)和[一期验收](ACCEPTANCE.md)。

## 1. 购买前先核对

选择单台 x86_64 Ubuntu Server 24.04 LTS，2 vCPU、2 GiB RAM、建议至少 40 GiB SSD。磁盘要同时放得下两版镜像、数据库、日志、14 天备份和一份恢复副本。确认有固定公网 IP、独立备份位置、SSH 密钥、控制台救援、SMTP 465 出站权限和域名管理权。核对当地上线要求。生产机不运行编译器、Vite 或 Mailpit。

云防火墙入站只允许管理员固定 IP 的 SSH 22 和网站 TCP 80/443。发布前限制 443 为验收来源；80 用于证书。勿开放 3100、5432、5433、8025、1025 或 Docker API。Docker 发布端口可能绕开 UFW，务必在云端核查。仅配置域名 A 记录指向该机，未验证 IPv6 不加 AAAA；不用 CDN 或额外转发层。稍后用 `getent ahostsv4` 对比公网地址。核对 172.29.116.0/28 不与现有网络重叠，若冲突须一起修改 compose 的子网、分配段、web 地址及 TRUSTED_PROXY 并重新演练。

## 2. 在新服务器安装 Docker

用普通运维账号 SSH 登录，执行 `sudo -i` 后以下服务器命令均在 root 的 Bash 里执行。仅限全新 Ubuntu 24.04；已有 Docker 不重复安装，先检查版本，勿删除其他服务。参考 [Docker 官方安装说明](https://docs.docker.com/engine/install/ubuntu/)。

```bash
cd /root
apt-get update
apt-get install -y ca-certificates curl openssl certbot unzip cron nano
install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod 0644 /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu noble stable" >/etc/apt/sources.list.d/docker.list
apt-get update
apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
systemctl enable --now docker cron
docker version && docker compose version
```

## 3. 在构建机制作并传送同一版本

在有足够内存的 Linux amd64 构建机、干净 Git 仓库根目录，检出通过 CI 且获批准的提交。不要把 `.env`、证书、数据库或工作目录整体上传。CI 仅本地检验，不发布。构建脚本为两镜像添加版本和提交号标签；基础标签可变，保存这次的镜像 ID、归档摘要与 Git 提交，不用同名重建代替回滚。

```bash
cd "$(git rev-parse --show-toplevel)"
git log -1 --oneline
bash deploy/build.sh
git archive --format=zip -o ../campus.zip HEAD
docker pull postgres:17-alpine
docker save ca-api:0.14.0 ca-web:0.14.0 postgres:17-alpine | gzip >../campus-images.tar.gz
cd ..
sha256sum campus.zip campus-images.tar.gz >SHA256SUMS
read -rp '运维账号@服务器地址: ' target
scp campus.zip campus-images.tar.gz SHA256SUMS "$target:"
```

在服务器 root 终端输入上传目录（如 `/home/运维账号`），通过另一可信渠道比对摘要，再导入。仅首次使用空的 `/opt/campus`。

```bash
read -rp '上传目录的绝对路径: ' inbox
cd "$inbox" && sha256sum -c SHA256SUMS
# 两项都 OK 才继续
docker load -i campus-images.tar.gz
mkdir -m 700 /opt/campus && unzip -q campus.zip -d /opt/campus
cd /opt/campus
bash deploy/configure.sh
nano .env.production
```

## 4. 填配置

脚本拒绝覆盖已有文件。它用 OpenSSL 生成 5 份独立随机值（每份 32 字节）：数据库管理、迁移、运行口令，以及认证和聊天证据密钥。不要换成示例或复用旧值。备份到受限密码库，记录配套版本。用编辑器填写 `SITE_HOST`（小写域名，无协议、斜杠或端口）、`SMTP_HOST`（服务商正式域名）、`SMTP_USER`、`SMTP_FROM`（已授权发件地址）、`SMTP_PASSWORD`（独立 SMTP 授权码，至少 12 字符；特殊字符按 Compose 单引号规则填写）。接收方为用户验证的数字 QQ 邮箱，发件人不必使用同一服务商。不要在聊天、命令行或工单输入秘密。

经授权公网发布时在文件末尾另起三行填 `BIND_IP=0.0.0.0`、`HTTP_PORT=80`、`HTTPS_PORT=443`。未设置时只映射回环 8080/8443，测试程序使用独立 Host/Origin；正式浏览器登录只用标准 443。保存后按 Ctrl+O、回车、Ctrl+X。不要 `source` 配置，也不要打印展开后的 Compose。

## 5. HTTPS 首签和自动续期

80 空闲、DNS 正确后操作。首签采用 standalone，启用网站后改 webroot，续签无需停机。以下需要支持 `reconfigure` 的 Certbot；若命令缺失，按 [Certbot 指南](https://eff-certbot.readthedocs.io/en/stable/using.html) 升级后再继续。不要在生产使用自签证书。

```bash
cd /opt/campus
chmod 600 .env.production
bash deploy/compose.sh config --quiet
host=$(sed -n 's/^SITE_HOST=//p' .env.production)
getent ahostsv4 "$host"
certbot certonly --standalone --cert-name "$host" -d "$host"
bash deploy/cert.sh
```

部署钩子先将文件暂存，独立核对叶证书剩余有效期超过 24 小时、站点域名、服务端用途、系统信任链及私钥配对。任一检查失败时保留在用文件，检查系统时钟、域名、完整链及私钥来源后重试。要在复制前单独预检，可执行 `bash deploy/check-cert.sh "$host" "/etc/letsencrypt/live/$host/fullchain.pem" "/etc/letsencrypt/live/$host/privkey.pem"`。不要在生产环境指定测试信任根。

## 6. 初始化、迁移与首次启动

```bash
cd /opt/campus
bash deploy/deploy.sh
bash deploy/healthcheck.sh
host=$(sed -n 's/^SITE_HOST=//p' .env.production)
curl -I "http://$host/teams"
curl -fsS "https://$host/api/v1/health/ready"
curl -fsS "https://$host/api/v1/version"
```

脚本使用独立项目 campus-live 和持久卷，先等 PostgreSQL 17，再创建 ca_owner 与 ca_app。前者单次运行 SQLx 0001–0012；后者无 DDL、只读账本、审计仅可读和追加。迁移失败即停止，按[回滚手册](ROLLBACK.md)排查。不要直接 `docker compose up`，那是开发配置。验收应见三服务 healthy、308、ok 与 0.14.0。TLS 证书私钥由 root 和容器 GID 101 读取；若开启用户命名空间映射需另核对 GID。

```bash
cd /opt/campus
host=$(sed -n 's/^SITE_HOST=//p' .env.production)
certbot reconfigure --cert-name "$host" --authenticator webroot --webroot-path /opt/campus/deploy/private/acme
install -d /etc/letsencrypt/renewal-hooks/deploy
printf '%s\n' '#!/bin/sh' 'exec /bin/bash /opt/campus/deploy/cert.sh' >/etc/letsencrypt/renewal-hooks/deploy/campus
chmod 700 /etc/letsencrypt/renewal-hooks/deploy/campus
systemctl enable --now certbot.timer
certbot renew --cert-name "$host" --dry-run
```

## 7. 单独授权首位超级管理员

仅在限制验收来源的正式站点，由获批负责人自行注册、验证并登录。在「个人资料 → 查看我的账号编号」取得本人公开 UUID，不要复制整个响应、令牌或 Cookie。现场复核人、UUID、工单和时间后执行：

```bash
cd /opt/campus
bash deploy/first-super-admin.sh
```

仅在项目使用本手册的 Compose 项目、环境文件和数据库名称，且运维人员已获独立授权时执行。自定义部署先核对项目目录、数据库、备份和权限，不要直接照搬。两次输入负责人完整 UUID。脚本锁定用户表，要求没有超级管理员，指定账号有效且无生效处罚。在同一事务内赋权、增加版本、撤销会话并追加 role.bootstrap。部署、升级和数据恢复不会调用它。旧 first-admin.sh 仅用于无管理员时指定首位普通管理员。

离线操作人、批准人、账号编号及时间另记工单。重新登录，从「个人资料 → 用户与权限」验证任免和记录。已有超级管理员须由其任命其他账号，禁止重复初始化。安排独立经办人处理关联案件。按[备份](BACKUP.md)启用定时任务，完成[一期清单](ACCEPTANCE.md)及开放批准。

## 环境与交付链

| 环境 | 服务与数据 | 验证重点 |
|---|---|---|
| 本地开发 | Windows PowerShell 或 Linux。Compose 启动隔离 PostgreSQL，端口仅绑定回环。Vite 用同源代理转发到 Axum。独立开发库、发信测试环境、标识清晰的虚构数据。 | 前后端热更新、迁移重放、浏览器深链接和错误追踪。 |
| CI | GitHub Actions 最小权限，锁定依赖，干净数据库，受信任发布任务方可写镜像。 | 格式、静态检查、单元、集成、并发、E2E、OpenAPI 差异、安全审计、前后端和镜像构建。 |
| 生产候选 | Linux 2 核 2 GB。Nginx 镜像携带前端构建产物，后端用多阶段 Rust Release 精简镜像，数据库用独立持久卷。 | 只发布必要入口，内部网隔离数据库，限制容器资源、健康检查、异常重启和日志轮转。 |

开发用 .env.example 提供口令占位、DB_PORT、API_BIND 和 DB_POOL_MAX。Release 的 serve 与 migrate 从进程环境读取 DATABASE_URL，须指定库名。服务端环境配置如下。生产用独立秘密注入和受限文件权限。严禁把秘密放入前端构建变量、仓库、日志和镜像层。

### 认证配置

| 变量 | 运行约定 |
|---|---|
| AUTH_SECRET | 认证专用随机密钥，32 字节以十六进制编码。各环境独立，轮换会使未使用的验证码及旧 CSRF 令牌失效，轮换前安排撤销会话。 |
| CHAT_EVIDENCE_KEY | Release 服务须单独生成 32 字节随机密钥，64 位十六进制，禁止复用 AUTH_SECRET。分开保管数据库和密钥。使用下文的离线命令对存量证据重加密。 |
| PUBLIC_ORIGIN | 必须是无路径、无末尾斜杠的规范 HTTPS 来源。仅调试版允许回环 HTTP，默认 http://127.0.0.1:5173 。代理保留原始 Origin。 |
| SMTP_HOST、SMTP_USER、SMTP_PASSWORD、SMTP_FROM | Release 服务必填，使用隐式 TLS 的 SMTP 中继（465）。调试版固定连接回环 1025。Mailpit 管理页仅限本机 8025，保留最多 50 封、最长约 1 小时。禁止对外开放，禁止用于生产。 |
| QQ_AVATAR_ENABLED | 默认 false。确认上游服务条款、隐私告知和固定来源 HTTPS 连通性后启用。关闭时不请求新头像。用户撤回始终清除缓存。 |

服务启动会校验必要配置。就绪探针不代表外部邮件或头像服务可用。上线前另行验证 SMTP 投递、失败告警、证书链，以及 Nginx 按真实来源限流。默认仅信 TCP 对端。仅当对端等于 TRUSTED_PROXY 时读取由 Nginx 重写的唯一 X-Real-IP，拒绝缺失或多值。

## 已实现的运行与排错流程

1. 在目标环境核对数据库与应用版本。开发命令见 [README](../README.md)。`campus-api migrate` 单独连接数据库，连接上限 5 秒，迁移执行上限 60 秒。超时后先核实锁和已提交版本，校验失败须核对迁移源文件与版本，禁止直接改迁移账本。
2. `campus-api serve` 或无参数启动。连接池最小 0、默认最大 5、获取超时 2 秒、空闲 300 秒、最长寿命 1800 秒。收到 Ctrl+C 或 Unix SIGTERM 开始优雅关闭，停止服务后等待池关闭最多 5 秒。
3. `/api/v1/health/live` 失败先检查服务、端口和代理。仅 `/api/v1/health/ready` 失败时，按请求编号检查日志中的 Timeout、Database 或 Schema，核对连接池、网络、权限和迁移。修复后重新检查。探针仅验证连接、迁移账本与当前 28 张应用表及 team_catalogue、case_overview 视图存在性。
4. 当前就绪检查严格匹配版本。升级须预留切换窗口，旧二进制遇到更高迁移版本可能拒绝就绪。生产回退必须先在隔离库确认版本兼容性。

## 版本升级、报名与导出

本版需要迁移至 0012，不会自动指定超级管理员。0.13.0 止于 0011。核对同版 deploy/grants.sql 对 team_modules 的读写、对 tool_modules 的读写与空分类删除授权。验证组队分类、拼车及工具增减。0.12.0 止于 0010。旧版 0.11.0 止于 0008。更新前后端后检查旧案件已回填，后台必须先领取再结案。禁止缓存证据响应和受限队列。保留 /tools、/tools/new、/tools/:id、/messages/:id、/activities/:id、/teams/:id、/me/*、/admin/* 的 SPA 路由回退。禁止代理缓存工具详情和 /api/v1/tools/{id}/visit 的 303 响应。原样转发核验后的 Location，下架或换链后复测旧版本返回 404 且无 Location。组队详情带访问者本人状态，禁止代理缓存。禁止代理缓存 CSV、账号及回执。关闭导出响应的代理磁盘缓冲，核对客户端 120 秒下载超时。按 501、1 万条合成报名测试并发读取、下载中断与清理，记录进程内存、池等待、磁盘增长和首页延迟。应用单次导出 100 行一批，全实例只允许一路，其他请求返回 429。浏览器会持有完整文件。上线前落实备份保留期限，隔离恢复后先清理过期报名再开放访问。

## 证据密钥轮换

1. 仅在获授权的维护窗口操作。备份并在隔离环境验证可恢复性。停止所有 API 及清理任务，确认数据库版本正确。单独封存旧密钥和旧备份。
2. 通过受控环境提供 DATABASE_URL、AUTH_SECRET、当前 CHAT_EVIDENCE_KEY、独立的 NEXT_CHAT_EVIDENCE_KEY。使用 32 字节随机值的 64 位十六进制表示，不将密钥写入命令参数、仓库、日志或聊天。
3. 运行 `campus-api rotate-evidence`。独占锁无法立即取得时停止。带证据的记录按编号分批锁表处理，逐项使用原案件编号验证新密文，成功只输出数量。全程保持停服。预留事务日志空间，按总证据量评估维护时长。
4. 成功后将新密钥设为 CHAT_EVIDENCE_KEY，移除 NEXT_CHAT_EVIDENCE_KEY，重启并验证探针及获授权的个案取证。旧备份必须配对旧密钥。若中断且提交状态未知，先保持停服并核对事务，不可直接覆盖密钥或重跑。需要恢复时使用已验证的同一批次数据和密钥，重跑过期清理。

## 实时连接的增量成本

本地命令见 [README](../README.md)。生产反代 /api/v1/ws 使用 HTTP/1.1 并转发 Upgrade、Connection、Host 和可信来源信息，禁用缓冲，空闲超时建议 75 秒，高于 25 秒心跳。仅开放 TLS。发布时停止接收新连接，向客户端发送重连提示，限时排空。单实例更新有短暂中断，客户端按游标恢复。

- 每条长连接消耗浏览器到代理及代理到后端两个连接、内核缓冲、TLS 和应用队列。先测空闲 RSS，再用增量除以连接数估计单连接开销。单实例最多 256 条连接，单账号 3 条，单连接 64 个无正文提示，合计至多 16,384 个排队提示。另计内核套接字、每连接任务、订阅集合、每轮至多 50 条回放和序列化内存。保护上限未经目标机压测，不代表承诺容量。限制文件描述符、并发连接、群发频率与慢消费者。
- 数据库写量取决于消息数，网络出站量近似为消息字节数乘在线收件人。用实际表与索引增量、WAL、备份和留存天数估算磁盘。批量清理，避免高峰全表扫描。头像缓存、哈希和历史补读需一并测峰值。
- 在下方三类 HTTP 负载外，分别测纯空闲、活跃群发、历史翻页、断线集中重连、退队撤权和慢读。逐级增加在线连接和每秒消息，固定群规模及文本大小，记录握手失败率、ack 与端到端 P95/P99、丢失或重复、队列水位、断开数、文件描述符、RSS、池等待和数据库增长。出现撤权后泄露立即停止并修复。不能用 HTTP 吞吐推断 WS 容量。

## 生产发布与回滚设计

1. 通过 CI 的提交生成带提交号和不可变摘要的镜像，保留前一个可用摘要、配置版本、迁移号与发布说明。构建和运行分离，运行进程尽量非 root。容器重启策略使用 unless-stopped，应用需支持信号优雅退出。
2. 授权后先核对磁盘、备份、证书、回滚窗口和数据库兼容性。单次任务执行 SQLx 迁移，失败停止切流。就绪后验证同域 API、前端深链接、首页分区、认证与旧记录可见性。重启再核对记录。
3. Nginx 为 /api/ 保留路径及正确状态码，禁止回退到 HTML。静态文件缺失返回 404，其余页面回退 index.html。入口文件重新验证，带内容哈希的资源长期缓存并压缩，动态响应禁存。限制体积和超时，证书续期后做外部检查，验证全站 HTTPS 后再启用 HSTS。
4. 健康检查失败先看请求 ID、容器日志、池等待、磁盘和迁移状态。无状态应用可回退到兼容的上个镜像。若新库与旧版不兼容，停止写入并评估前向修复。未经授权不得覆盖数据库或丢弃新写入。
5. 每日及迁移前用 pg_dump 自定义格式备份，校验摘要，异机加密保存，设权限和过期清理。恢复用 pg_restore 写入新建隔离库，核对版本、约束、行数、抽样详情及访问权限，撤销旧会话并验证只读应用。记录耗时、备份时间和潜在丢失窗口，获得切换批准后才改连接。保留旧库以便撤回。恢复目标和留存待定。

## 2 核 2 GB 试验起点

下表为**待测参数**，没有实测容量含义。先记录空闲基线，按峰值及系统余量调整，禁止把各项上限直接当常驻占用。

| 资源 | 初始实验值 | 重点观察 |
|---|---|---|
| SQLx | 单实例最小 0、最大 5 条连接，获取超时 2 秒，对照 3 和 8 | 排队、超时、连接闲置、长事务。迁移及备份连接另算。 |
| PostgreSQL | shared_buffers 128 MiB，work_mem 2 MiB，max_connections 20 | work_mem 可按多个算子分配。关注慢查询、临时文件、自动清理、磁盘与页缓存。 |
| Rust 服务 | 两个运行工作线程作为起点，密码计算初始同时 1 个，预留有界等待 | CPU 饱和、哈希内存、RSS、阻塞池耗时。按安全参数实测登录成本。 |
| Nginx 与宿主 | 静态压缩、非首屏图片懒加载、限制并发和正文，日志初拟每容器 10 MiB × 3 | 给系统、Docker、文件缓存、备份与发布峰值保留至少 512 MiB 试验余量。监测 OOM 和磁盘。 |

tracing 结构化记录请求 ID、UTC 时间、方法、路由模板、状态、耗时和安全错误类别。日志输出标准流，由容器轮转。慢查询仅记录模板和时长，禁止绑定值。若页面慢，先区分脚本体积、请求排队、数据库扫描或外链延迟，分别测量。

## 可复现的测量协议

- **固定输入**　记录提交、镜像摘要、内核、CPU 限额、内存、数据库版本、连接池、数据生成种子和分布。建议小样本各 1000 条队伍和工具、30 个活动，再以十倍数据复测。固定活跃比例、关键词命中率和统一截止基准。隔离环境、独立压测机，避免污染生产。
- **三类负载**　首页一次访问并发读取四个分区，任一失败即记整页失败，整页延迟取最后完成时间。另测项目开发筛选 qt、按标签搜索“接口测试”，再测无命中和深页。分别统计 HTTP 请求及完整任务，另做浏览器冷启动测量。
- **逐级条件**　建议 1、5、10 个并发虚拟用户逐级测，预热 60 秒，稳定运行 180 秒，每组重复三次。每轮恢复相同快照。冷缓存单列。出现持续超时、资源告急或服务不健康即停并保留失败记录。
- **采集与复核**　负载端记录总数、平均、P95、P99、每秒完成量及错误率，错误含非预期状态、超时和内容断言失败。每秒采样容器 CPU、RSS、宿主可用内存、数据库活动与总连接、池等待。分轮保存原始样本，不平均分位数。用隔离库的执行计划检查慢查询、排序和索引收益。
- **报告字段**　环境、版本、时间、数据量、并发、接口、样本数、均值及分位数毫秒、请求或任务每秒、错误占比、CPU 峰值、内存峰值、连接峰值、异常说明。首次完整结果才作为基线，由负责人据此定预算，后续同条件复测。本地短测结果见[测量记录](CAPACITY.md)，目标机的独立压测和长期预算仍待确定。
