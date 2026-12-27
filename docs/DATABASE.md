# 数据模型与一致性设计

以下为 PostgreSQL 逻辑模型，共 12 张候选表。Q2 按邮箱方案，Q5 按固定总数，Q6 按投稿和条目分离。未生成 DDL、迁移或示例数据。

## 关系概览

```text
users 1 ── N sessions / auth_tokens / idempotency_keys
users 1 ── N teams (captain_id) ───────────────┐
users 1 ── N tool_submissions (author_id) ────┴── review_events (二选一)
                    │ 1
                    └── 0..1 tools
teams 或 tools 1 ── N reports
users 1 ── N audit_events / reports / review_events
club_profile 单例         activities 独立维护，以关键词跳转组队
```

队伍和工具投稿各自可有多轮审核记录。工具条目必须有一条获准投稿，维护者推荐工具也走投稿流程。活动可独立于招募存在，关键词是可清除的搜索条件，不绑定某支队伍。

## 字段与约束

约定主键 id 为 bigint identity，接口用十进制字符串传输以免 JavaScript 丢失精度。编号与可见性无关。所有表含 created_at，以下“可变”表另有 updated_at 和 version bigint，初值 1，每次写加一。时间均为 timestamptz，核对日期由 checked_at 转北京时间展示。未标 ? 的字段必填。引用用户均为 bigint 外键，限制删除。简写 t 表示 text，n 表示 integer，b 表示 boolean。枚举采用 text 加 CHECK，字符串去首尾空白后非空，长度与 [接口](API.md) 同步。

| 表 | 主要字段 | 约束与索引 |
|---|---|---|
| users · 可变 | email_key t，password_hash? t，verified_at?，role t，status t | 规范邮箱唯一。角色 member / maintainer，状态 pending / active / disabled。激活需已验证并设密。 |
| sessions | user_id，token_digest bytea，csrf_digest bytea，last_seen_at，expires_at，revoked_at? | 摘要唯一。按 user_id 批量撤销，按 expires_at 清理。 |
| auth_tokens | user_id，purpose t，token_digest bytea，expires_at，consumed_at? | verify / reset 两种用途。摘要唯一，按用户和用途撤销，按到期清理。 |
| club_profile · 可变 | name t，intro t，directions text[]，join_steps text[]，recruiting b，public_contact t，notice_text t，notice_url? t，updated_by | 单例 id 固定为 1。步骤、方向非空，暂停时仍有通知途径。 |
| activities · 可变 | title t，starts_at，ends_at，venue t，eligibility t，registration_deadline，registration_url? t，signup_note? t，team_keyword? t，recap? t，published b，updated_by | starts_at 小于 ends_at，报名截止不晚于结束。无链接须有参加说明。已发布记录按 starts_at、id 取有序窗口。 |
| teams · 可变 | captain_id，title t，category t，capacity n，vacancies n，skills text[]，tasks t，schedule t，deadline，contact_kind t，contact_value t，consented_at，review_state t，round n，published_at?，closed_at?，closed_by? | 三类枚举，群号或群链接。总数至少 2，缺额从 0 到总数减 1。仅 approved 有发布时间且可关闭，关闭人和时间同空同有。队长与更新时间、待审队列、公开排序分别建索引。 |
| tool_submissions · 可变 | author_id，name t，original_url t，url_key t，experience t，review_state t，round n | url_key 普通索引可查重，允许多人推荐同址。按作者和时间、待审时间检索。 |
| tools · 可变 | submission_id，name t，category t，purpose t，tags text[]，guide t，cost t，login_required b，url t，url_key t，checked_at，checked_by，listed b，featured_rank? n，updated_by | submission_id 唯一外键，url_key 唯一含下架记录。推荐位正数且非空时唯一，下架清空推荐位。已上架按分类、发布时间基准 created_at、id 查询。 |
| reports · 可变 | reporter_id，team_id?，tool_id?，target_version bigint，url_snapshot? t，description t，status t，resolution? t，handled_by?，handled_at? | 两种目标外键恰选一个，工具反馈才存地址快照。open / resolved / dismissed，结案需处理人、时间与结果。按状态及时间取队列。 |
| review_events | team_id?，submission_id?，round n，actor_id，action t，reason? t，target_version bigint | 目标外键恰选一个。submit / approve / return，退回必填原因。各目标加轮次各建决定部分唯一索引，每轮只准一次决定。 |
| audit_events | actor_id，action t，resource_type t，resource_id bigint，request_id uuid，reason_code? t，result_version? bigint | 仅追加。按对象和时间追溯。跨域对象采用受限类型和编号，避免删除历史产生级联。 |
| idempotency_keys | user_id，operation t，key uuid，body_digest bytea，resource_id bigint，expires_at | 用户、操作和键组合唯一，按到期清理。仅对已登录投稿和举报使用，不保留响应正文。 |

## 状态与读写边界

招募及工具投稿共用审核词汇，分别持有状态。首次提交 pending，退回 returned，重提恢复 pending 并递增 round，通过 approved。只允许本人在 returned 编辑重提。审核事件 action=submit 记录每次提交时间，重提按最新一轮重新排队。审核记录按轮次保留决定和理由，避免长期复制联系方式。审核结果和上架状态独立，已下架不退回投稿。

| 按顺序命中的条件 | 对外状态 | 首页和列表 | 公开详情 |
|---|---|---|---|
| 未通过或对象不存在 | 不可见 | 无 | 404，不透露审核状态 |
| closed_at 有值 | closed | 无 | 招募已结束 |
| deadline 小于等于判定时刻 | expired | 无 | 已截止 |
| vacancies 为 0 | full | 无 | 已满员 |
| 其余通过记录 | recruiting | 可见 | 允许联系，受 Q1 约束 |

仅 recruiting 的详情可投影联系字段。终止状态只取编号、标题、状态、判定时间。工具下架旧页也只取编号、名称和状态。公开列表无联系字段、工具原链、身份或审核信息。审核原因只供本人和授权维护者查看。

- 使用统一只读查询或视图计算状态。每条语句用 statement_timestamp() 判定，持锁等待后另发条件写语句重新取时，禁止使用请求开始时刻批准过期记录。时钟相关条件在写入和读取时校验，禁止把当前时间放入永久 CHECK 或部分索引谓词。
- 待审和退回记录要求缺额大于零。首投或重提时已有数和缺额均为正，服务端用受检加法生成 capacity，之后已有数等于 capacity 减 vacancies。到期、关闭后不可改缺额。允许维护者因异常在到期后关闭，关闭优先。
- 活动已发布且 ends_at 晚于判定时刻才进入近期。到达 registration_deadline 即关闭报名，只有未截止且地址有效才返回报名链接。仅结束且已发布并有 recap 的记录进入回顾。
- 公开队伍候选索引按 published_at、id 逆序，条件为已通过且未关闭且缺额大于零。截止动态过滤。类别复合索引依据选择性和执行计划决定。无推荐位时不自动补齐首页。
- 按固定字段使用参数化 ILIKE 子串匹配，转义百分号、下划线和转义符，数组用 EXISTS 与 unnest。类别与关键词取交集。url_key 规范化协议和主机大小写、默认端口，保留路径、查询和片段语义，禁止自动删除参数。语义重复由维护者判断。

## 事务与竞态

| 场景 | 拟用机制 | 验收断言 |
|---|---|---|
| 重试与双击 | 先查重，未命中则事务内写对象并插入唯一幂等键，键冲突回滚本次写入后再读胜出记录。相同键及同正文返回原编号，异正文 409。 | 两个请求仅一条对象和一次提交事件。键有效期暂定 24 小时。 |
| 两位维护者审核同一轮 | 锁住目标行，重查角色、状态、版本、作者和截止条件，条件更新和事件原子提交。 | 一个决定成功，另一个冲突。过期审批不产生发布记录，可带原因退回。 |
| 两窗改最后一个缺额 | 按编号、归属、版本、时间、关闭和合法范围执行条件更新，版本加一。 | 同一版本最多一次成功。负数及越界写失败，不引入点击占位。 |
| 改名额与关闭冲突 | 二者均比较 version。关闭先提交则更新不得恢复；更新先提交则关闭方刷新再确认。 | 不发生陈旧覆盖，成功关闭后详情始终无入口。 |
| 同址两条工具同时收录 | 锁投稿后插入条目，唯一 url_key 冲突回滚审批并返回重复提示。 | 只产生一个条目，另一投稿仍待处理。 |
| 反馈与换链并发 | 锁定目标并核对版本，再锁反馈，变更、处理结果和审计同事务。 | 版本不符须重新核实，不能误下架新版。 |

默认 READ COMMITTED 配合条件更新、行锁及唯一约束。敏感写入先复核并锁定操作者账号，再按目标、反馈顺序取锁。外部邮件、链接核对和长耗时操作均不占事务。无权与不存在按披露策略处理，有权但版本落后才返回冲突。

## 迁移与生命周期

SQLx Migrations 单调递增，发布任务串行执行。分离迁移与运行账号。先加兼容字段，分批回填与校验，再收紧约束，跨版本确认无旧读写后另批移除。已应用文件不可重写。CI 在空库和上一版副本验证，生产变更前备份、验证恢复并取得授权。内容优先关闭、停用或下架，保留稳定编号。定期清理令牌、会话和幂等记录。联系方式、反馈快照、历史和备份留存需在试用前确定，见 [安全设计](SECURITY.md)。
