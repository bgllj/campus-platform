# PostgreSQL 实体关系与状态

## 0.14.0 迁移

SQLx 用 `_sqlx_migrations` 记录版本、执行结果和校验和。当前共 30 张应用表和 team_catalogue、case_overview 视图，无学籍数据。迁移 SQL 随二进制内嵌，服务启动时不自动执行。

| 迁移 | 结构与约束 | 回退边界 |
|---|---|---|
| [0001](../backend/migrations/0001_audit_events.up.sql) | 主键 id 为 bigint identity。request_id 为 UUID，actor_id、resource_id 为正 bigint。可空的 resource_version、case_id 有值时也须为正。action、resource_type、reason_code 为受格式与长度限制的文本代码。created_at 由数据库写入 timestamptz。 | 触发器拒绝 UPDATE、DELETE、TRUNCATE。[回退脚本](../backend/migrations/0001_audit_events.down.sql) 在独占锁内确认表为空，否则失败并保留记录。 |
| [0002](../backend/migrations/0002_audit_lookup.up.sql) | 为资源历史建立 (resource_type, resource_id, created_at DESC, id DESC) 索引，另建 request_id 索引。 | [回退脚本](../backend/migrations/0002_audit_lookup.down.sql) 只移除这两个索引。 |
| [0003](../backend/migrations/0003_identity.up.sql) | 新增 users、verification_codes、sessions、avatar_cache 及约束、唯一键和过期索引。 | [回退脚本](../backend/migrations/0003_identity.down.sql) 仅限空库，有账号或验证码时拒绝回退。 |
| [0004](../backend/migrations/0004_club.up.sql) | club_profile 单例、activities、activity_registrations。活动公开 UUID、版本、方式和时间约束，每人每活动一份。 | [回退脚本](../backend/migrations/0004_club.down.sql) 独占检查，有活动或资料已更新时禁止回退。 |
| [0005](../backend/migrations/0005_teams.up.sql) | 队伍、专属房间、成员期间、招募、修订、审核、申请、通知、评论、点赞、举报和幂等键。 | [回退脚本](../backend/migrations/0005_teams.down.sql) 在回退前检查队伍和请求键，有数据则拒绝。 |
| [0006](../backend/migrations/0006_chat.up.sql) | 公告版本、房间和成员期间组合外键、消息序列、去重键、到期索引、独立案件证据。 | [回退脚本](../backend/migrations/0006_chat.down.sql) 遇到消息、案件、已使用的序号、公告版本变更或禁言记录会拒绝回退。 |
| [0007](../backend/migrations/0007_tools.up.sql) | 工具投稿、条目、决定记录、失效反馈及其索引。 | [回退脚本](../backend/migrations/0007_tools.down.sql)锁定四表，任一有数据时拒绝执行。 |
| [0008](../backend/migrations/0008_governance.up.sql) | case_files、sanctions、can_handle 与 case_overview。旧举报按原编号回填，不复制消息密文。 | [回退脚本](../backend/migrations/0008_governance.down.sql)发现新增类型、经办记录或处罚即拒绝。 |
| [0009](../backend/migrations/0009_carpool.up.sql) | 招募修订新增起点、终点、出行方式、人均预估费用及出发索引。普通修订四字段为空。 | [回退](../backend/migrations/0009_carpool.down.sql)检查历次修订，存在拼车即拒绝。 |
| [0010](../backend/migrations/0010_team_modules.up.sql) | recruitment_revisions.category 外键引用 team_modules.code。四个内置代码，名称忽略大小写唯一，版本递增。 | [回退](../backend/migrations/0010_team_modules.down.sql)在有新增或修改分类时拒绝。 |
| [0011](../backend/migrations/0011_tool_modules.up.sql) | tools.category 外键引用 tool_modules.code，保留三个初始代码、链接版本及上架状态。名称忽略大小写唯一。 | [回退](../backend/migrations/0011_tool_modules.down.sql)要求仍为三项初始配置，拒绝丢弃自定义设置。 |
| [0012](../backend/migrations/0012_super_admin.up.sql) | 扩展角色、招募与工具状态及事件约束。保留全部原账号与稿件，不自动提权或收录。已有新角色或新状态时 down 由约束拒绝。 |

### 分类与拼车状态

- 发布锁定启用分类。修改已有队伍先锁队伍，再共享锁定目标分类。管理端独占锁定分类行并校验版本，配置和审计同事务提交。停用仅暂停招募活动，保留待审申请、成员、群聊及审核状态。期间申请可撤回、拒绝或自然过期。重新启用后仍受原招募状态限制。
- 行程时间复用 deadline，方向按起终点分别匹配。批准后成员加一，余座减一，退出反向变化。出发即截止，停止申请及通过审批。已有待审或其他在队成员时禁止改路线、时间、费用或方式。过期后不能通过编辑复活。

### 反馈与处罚关系

- reports、chat_reports 与对应 case_files 共用 UUID，原表与案件同事务创建、结案。用户违规和其他异常只写 case_files。已清理的历史消息若无法关联作者，禁止猜测账号。tool_feedback 仍按工具版本核验。
- 每个案件有一个举报人，至多一位被举报人、一位当前经办人和一条处罚。can_handle 排除双方及队伍历任成员、编辑。领取、交回、延期、结案和解除改变案件版本。经办权满 30 天或原经办人不再符合条件时可由其他无关联管理员接手。
- 处罚跟随案件，不允许客户端指定目标账号。生效时按账号锁串行校验。账号禁言自动到期，封禁人工解除。撤销保留操作人、理由和时间。证据访问审计绑定案件内部编号、版本、操作者和用途码。消息正文只在 chat_reports 的 evidence 中单条加密留存。

### 工具关系与生命周期

- 每款工具属于一个模块。公开条件是 tools.listed 和 tool_modules.enabled 同时成立。审核收录、维护保存及新反馈共享锁定目标模块，管理操作独占锁定模块并比对版本。删除由外键拦截在用模块，包含下架记录。启停、名称和排序只改变模块版本。

- 每个用户可有多份 tool_submissions。同一用户、同一 url_key 只能有一份 pending。退回后可带版本修订重提，审核锁定投稿、校验版本与回避关系。approved 与创建 tools、记录决定和审计同事务提交。
- 每份投稿最多对应一个 tools 条目，条目有独立版本。全表唯一 url_key 保留下架地址。可空且唯一的 featured_rank 取 1–3，下架同事务清空推荐位。收录冲突回滚，另一份投稿仍待处理。
- 每份投稿对应多条 tool_events，保留决定所针对的投稿轮次或条目版本、经办人、原因与时间。审计只记结构化引用。每个工具可有多份 tool_feedback，每份冻结所见名称、地址和版本，同人同版本至多一份未结反馈。处理时锁定条目和反馈，校验版本。仅同版本允许联动下架。

### 群聊关系与生命周期

- 每个房间和成员期间分别通过 (id, team_id) 约束消息归属。消息以房间内 seq 定位，保留期内按 (membership_id, client_id) 去重。quote_seq 必须更小，读取时校验同房间、可见期、隐藏状态。过期删除目标不会级联删除回复。
- 入队时 join_seq 与 last_read_seq 初始化为房间末序号。只读 seq 大于 join_seq 的内容。已读只在当前期间单调推进，不能超过本连接已同步位置。退出、移出或解散结束本期间，再次入队分配新 UUID。
- 群公告独立版本递增。禁言挂在具体成员期间，超时自动恢复，转为队长时清除。聊天记录滚动保留 90 天，到期立即不可查。每 5 分钟分批删除，每次至多 500 条。
- 举报按房间、消息序号、举报人唯一，独立于原记录保存。创建待办时记录 30 天后复核日期。结案后满 90 天分批清空证据，保留案件进度。领取与结案按 case_files 版本进行。

### 队伍与招募关系

- teams.id 也是招募公开编号。teams、recruitments 与 chat_rooms 一对一。发布事务写入三者、首版修订和队长成员关系。延迟约束在提交时校验队长在队、人数上限和解散后无人留队。评论区通过 team_id 关联招募。
- team_catalogue 统一投影当前修订、队长公开资料、有效人数、缺额和状态。队伍 version 保护编辑、审核、转让和开关等管理操作。成员变化锁同一父行，按实际人数复核容量。申请另有 version。成员期间使用随机 UUID，重新加入生成新值，旧移除或转让命令失效。
- review_events 按修订留存决定及原因。reports 在本阶段仅绑定招募修订及可选的同队评论。处置时更新 outcome、resolved_at 和 resolved_by。通知在所属事务内插入，通知翻页用当前用户记录的时间和 UUID。到期清理批量终结申请并通知。幂等键 24 小时后分批清除，每次至多 500 条。

### 协会与报名关系

- club_profile 只有 id=1 一行，协会名称固定。users 1 对多 activity_registrations，activities 1 对多 activity_registrations。报名记录包含提交时昵称、按题序排列的 JSONB 数组、提交时间与两个外键，唯一键为 (activity_id,user_id)。导出索引为 (activity_id,id)。
- 草稿 ⇄ 已发布，原 UUID 保留。仅已发布活动对外可见。无需报名固定为 none，其余按数据库时钟从 upcoming 进入 open 再进入 closed。撤回不删除报名。已有提交时，题目、方式和活动结束时间不可更改，调整报名窗口仍须早于或等于活动结束。
- 未报名 → 已提交 → 到期不可读 → 物理清理。写时依次复核并锁定账号、会话、活动，检查版本和同意，再在插入语句中复核时间并用唯一约束防重。首次报名与 locked 标志同事务提交。到期依据活动结束时间加 90 天。每 300 秒最多清理 500 条，清理后不解锁。
- 导出在同一事务锁活动、确定最大报名编号、写审计并提交。按主键逐批读取，不包含此后新报名。若清理或数据库中断使后续批次缺失，下载可能失败。

### 身份数据的实际关系

- users.id 内部使用，public_id 为公开随机 UUID。email_key 存规范化邮箱，仅服务端认证和授权头像拉取可读。verified_at 在注册成功时记录，数据库没有学号或在校认证标记。密码保存 Argon2id PHC 字符串。
- verification_codes 以邮箱和用途为复合主键，可先于账号存在。每次重发替换该用途的 MAC 和有效期，错误计数最多 5。验证通过后在事务内以未消费、未过期、尝试数和 MAC 为条件更新，再完成注册或密码重置。
- 每个用户可有多个 sessions。只存随机令牌的唯一 SHA-256 摘要，按用户和最近编号管理活跃会话。登录完成哈希验证后锁用户行重查密码版本，防止与重置并发时复活旧凭据。
- 用户可有一份头像缓存，授权时生成随机 avatar_permission。缓存通过 user_id 和 permission 复合外键绑定本次授权，另生成唯一 opaque_key 提供站内读取。撤回事务先删除缓存再清空授权。延迟返回的上游结果须再次匹配授权代次。
- 每 5 分钟分表清理过期验证码、撤销或过期会话及过期头像，每次每表最多 500 条，跳过锁定记录。所有读取先检查有效期，不依赖清理时机。

审计由业务事务传入管理员身份和结构化操作，写入失败须回滚整个事务。当前 actor_id 与 case_id 只受数值约束，管理业务落地时按案件和账号验证引用并保留历史编号。多类型资源由所属领域在事务中验证。

就绪检查要求已成功应用的版本和校验和逐项等于内嵌的正向迁移，且能解析 20 张应用表及组队视图。空库、少版本、多版本或校验和变化都会拒绝就绪。该检查无法发现任意手工 DDL 改动。回退按版本分别提交，0001 拒绝回退时 0002 可能已撤销，应重新运行 migrate 恢复索引。回退演练只用于隔离库，生产升级优先追加修正迁移。

## 角色与事件

任免沿用 users.version、sessions.revoked_at 和 audit_events。每次变更关联一位操作人和一位目标用户，版本取变更后的用户版本。首次指定标记 role.bootstrap，站内任免标记 role.旧角色.新角色（超级管理员缩写为 super）。禁止更新或删除审计。角色变化不改变成员关系或已有内容状态。

招募免审关联当前 team_id 和 revision，写 review_events 及 team.exempt 审计。工具收录以投稿为唯一来源，免审写 tool_events.exempt 与 tool.exempt 审计，本人后续修改记 self_updated。核验人等于原作者表示当前工具版本免审。下架状态独立，版本、模块或唯一性冲突以及审计失败均回滚。

## V0.7 业务逻辑设计

下列业务实体按阶段落地。账号与审计使用 bigint，队伍和成员期间等使用 UUID，公开 ID 使用随机 UUID，与邮箱无关。时间均为 timestamptz。默认必填，? 表示可空。时间戳及版本字段以对应迁移为准。枚举加 CHECK，关联 ID 为外键，历史优先限制删除。下列为核心字段和约束。

## 关系与表

| 实体 | 数据及关系 | 约束和索引 |
|---|---|---|
| users | email_key、password_hash、verified_at、nickname、role、status、avatar_consent_at? | 数字 QQ 邮箱规范值唯一。member / admin / super_admin，active / banned。注册验证成功才建用户。 |
| verification_codes | email_key、purpose、code_mac、expires_at、attempts、consumed_at? | register / reset 隔离，每邮箱用途只一条未作废记录。按到期清理。 |
| sessions、avatar_cache | 前者多对一用户，token_digest、expires_at、revoked_at?、last_seen_at。后者按用户唯一，opaque_key、expires_at、受限图像数据 | 摘要和图片键分别唯一。撤回同意清除缓存。 |
| club_profile、activities | 协会资料、状态、官方渠道和版本。活动包含介绍、起止、地点、条件、报名模式与窗口、链接、题目、组队关键词、回顾、发布及锁定标记、版本。 | 开始早于结束。外链与表单互斥。已发布活动按开始时间索引。 |
| activity_registrations | activity_id、user_id、nickname、answers、submitted_at | 唯一报名，按序导出。禁止替他人提交。 |
| teams | captain_id、capacity、version、dissolved_at? | 以 dissolved_at 派生 active / dissolved，总容量 2–100。提交时延迟约束触发器验证在任队长是活跃成员，活跃人数不超容量。 |
| team_memberships | team_id、user_id、joined_at、join_seq、ended_at?、end_reason?、muted_until?、last_read_seq | 每次入队独立期间，未结束的 (team_id,user_id) 部分唯一。按用户查活跃队伍。队长角色由 teams 指向。 |
| recruitments | team_id 唯一、creator_id、current_revision、published_at、closed_at?、removed_at? | 与队伍一对一。公开候选按发布时间和编号倒序。关闭与下架独立。 |
| recruitment_revisions | team_id、revision、editor_id、title、category、skills、tasks、schedule、deadline、capacity_snapshot | (team_id,revision) 唯一，重要修改生成新修订。容量执行值取 teams。 |
| applications | team_id、applicant_id、intro、skills、reason、state、decided_by?、decided_at?、membership_id? | 每人每队仅一条 pending，按队伍、状态、时间索引。录取与成员期间一对一，拒绝空正文。 |
| comments、comment_likes | 评论属招募，author_id、root_id?、reply_to_id?、body、state、pinned_at?。点赞关联评论与用户 | 复合外键确保同招募，触发器限制 root 为一级，点赞二元唯一。按置顶和时间排序。 |
| chat_rooms | team_id 唯一、last_seq、announcement?、announcement_version、archived_at? | 一队一群。锁房间分配递增序号。无独立群身份表。 |
| chat_messages | room_id、seq、membership_id、client_id、body、quote_seq?、sent_at、hidden_at? | (room_id,seq) 唯一支持双向游标，(membership_id,client_id) 唯一去重。引用限定同房间、较早且可见。按时间分批清理。 |
| notifications | recipient_id、kind、team_id、read_at? | 由业务状态转换防重，按接收人、时间和编号索引。只含提示及资源编号。 |
| tool_submissions、tools | 投稿作者、名称、原链、体验、轮次、审核状态。条目按投稿唯一，分类、用途、标签、指南、费用、登录、url_key、url、checked_at、checked_by、listed、featured_rank? | 发布条目规范网址唯一，推荐位非空唯一。下架清推荐位，换链经核验。 |
| review_events | team_id、revision、action、actor_id、reason | 关联具体招募修订，保留批准、免审、下架和恢复记录。工具决定由 tool_events 单独记录。 |
| chat_reports | id、room_id、seq、reporter_id、kind、evidence、review_due_at、resolved_at?、outcome? | 逐条举报，证据是独立密文，按复核及销毁期限建索引。 |
| reports、case_files | 类型、原目标、举报人、被举报人、受理人、版本、处理结果 | 未结队列与本人查询索引。同一人对同一账号只保留一份未结举报。 |
| sanctions、audit_events | 账号处罚类型、对象、原因、起止、撤销时间。审计关联操作者、动作、对象、案件?、原因码、版本、request_id | 按用户和生效期检索。封禁与 users 状态同事务更新。审计仅追加，不保存正文。 |
| idempotency_keys | user_id、operation、key、body_digest、resource_id、expires_at | 三元唯一，初拟 24 小时，不缓存敏感响应。 |

关系摘要为 users 经 team_memberships 多对多关联 teams。每队各一条 recruitment 和 chat_room。招募拥有修订与评论，评论拥有点赞。申请获准产生唯一新成员期间。成员期间一对多关联消息。入群时 last_read_seq 初始化为 join_seq，未读按此后可见且非自己发送的消息统计。

## 状态转换与守卫

| 对象 | 转换 | 前置、结果与异常 |
|---|---|---|
| 队伍 | active → dissolved，终态 | 队长确认或授权违规处置。归档招募、评论和群，终结未决申请、成员期间，撤订阅并通知。 |
| 招募审核 | 发布或重要编辑 → pending → approved / exempt / removed | pending 即公开，受独立关闭、下架等限制。下架修订保持隐藏直至管理员批准恢复，禁止编辑绕过。过时修订决定返回 409。 |
| 招募读状态 | 解散 → 下架 → 队长封禁暂停 → 主动关闭 → 截止 → 满员 → 招募中，首个命中生效 | 仅最后一种可申请和出现在首页列表。前三者对外隐藏，下架和暂停期间当前成员仍可查看本队详情，关闭、截止、满员仍可讨论。重新开放或延期重新校验。 |
| 申请 | pending → approved / rejected / withdrawn / expired / cancelled | 队长决定、本人撤回、时间到期或关闭等取消。终态不得重复处理。满员不批准也不清空队列。结果和失效原因写通知。 |
| 成员 | 无 → active → left / removed / dissolved | 仅创建队伍和批准申请产生。离开后释放位置，历史不删除。再次入队新建期间。转让须为另一活跃、未封禁成员，原队长转普通成员后方可退出。 |
| 工具反馈 | 待处理 → 已结案 | 处理结果、经办人和时间同时写入。不可重复结案，旧版本反馈不得下架当前条目。 |
| 工具 | pending → returned → pending 或 pending → approved / exempt | 通过与收录原子提交，listed ↔ unlisted 由管理员核验，失效反馈不自动下架。 |
| 评论与案件 | visible → deleted / hidden。待领取 → 经办 → 结案，经办可交回 | 删除取消置顶，违规内容隐藏。结案须理由、处理者和时间。敏感证据访问另记审计。 |

## 并发与时间

- 每队成员、申请、转让、容量、招募变更均在短事务中复核账号和会话，以队伍父行为写入串行边界，随后处理申请或修订及房间。默认 READ COMMITTED，先锁队伍再以新语句查询有效成员数和数据库当前时间。容量变化和成员写入共用父行锁并由约束触发器兜底，不允许直接提交缺额。
- 两人争最后名额时先获锁者提交，后者重算发现已满返回 TEAM_FULL。并发退队与审批按同一顺序串行。申请批准、成员期间、读取房间序号、通知与审计同事务，任一步失败全部回滚。重复键同体取已有结果，异体冲突。锁等待后再次检查截止，禁止过时写入。
- 延长截止或显式重开前先结算上一窗口未决申请，不复活旧申请。读取用服务端时钟即时判定。到期处理器分批锁队伍、复核并写入失效通知，重跑不重复。清理任务不决定可见性。
- 活动报名区间为 [signup_start, signup_end)，临界点用服务端时间。列表分类和关键词取交集，组队使用参数化 lower 和 strpos 做字面匹配。列表和预览复用有界查询，批量统计避免 N+1。按实际执行计划调整。
- SQLx 按版本增量迁移。先兼容扩展再回填收紧。CI 验证空库、升级与重复执行，已应用迁移不可修改。归档不等于永久留存，期限见 [安全设计](SECURITY.md)。
