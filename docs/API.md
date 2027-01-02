# REST 契约与错误处理

同源 /api/v1，UTF-8 JSON，字段 snake_case。下表是业务目标清单，实际交付以 [进度](PROGRESS.md) 为准。使用 utoipa 从路由注解与 DTO 生成 OpenAPI，CI 对参数、权限、成功和错误响应做差异检查。实时事件另见 [WS 协议](WEBSOCKET.md)。

## 0.14.0 系统接口

当前契约共 83 条路径和 96 个操作。招募与工具检索均拒绝含空字符的关键词，返回 422。

以下四条接口均可匿名 GET，无请求体、路径参数或必填查询参数。响应头包含服务端新生成的 UUID v4 `X-Request-ID` 和 `Cache-Control: no-store`。未知路径返回 404 NOT_FOUND，已知路径不支持的方法返回 405 METHOD_NOT_ALLOWED 并保留 Allow。

| 路径 | 成功响应与依赖 |
|---|---|
| /api/v1/version | 200，`{"data":{"version":"0.14.0"}}`，版本取自 Cargo.toml。 |
| /api/v1/health/live | 200，`{"data":{"status":"ok"}}`，只检查服务能否接收请求。 |
| /api/v1/health/ready | 200 时与 live 同体。2 秒内无法取得连接、执行查询或验证迁移、30 张应用表和两个视图则返回 503。 |
| /api/v1/openapi.json | 200，直接返回 OpenAPI 3.1 文档，供工具读取。 |

只有 ready 访问数据库。请求编号在失败响应体与响应头中一致。就绪失败示例为

```json
{"request_id":"00000000-0000-4000-8000-000000000001","error":{"code":"UNAVAILABLE","message":"服务暂未就绪，请稍后重试"}}
```

从仓库根目录运行以下命令更新 [OpenAPI 快照](openapi.json)。契约测试对照运行时生成值、快照和路由的实际响应状态，避免文档漂移。

```powershell
cargo run --locked --manifest-path backend/Cargo.toml -- openapi > docs/openapi.json
```

## 角色、任免和本人发布

以下接口以 /api/v1 为前缀。GET /me 的 role 为 member、admin 或 super_admin。只有 super_admin 可使用以下三个接口。写操作需同源 Origin、会话和 X-CSRF-Token。

| 方法与路径 | 约束和返回 |
|---|---|
| GET /admin/users | q 可缺省，最多 64 字，匹配昵称片段或完整公开 UUID。按 page、page_size 分页。返回 id、nickname、status、role、version |
| PUT /admin/users/{id}/role | 提交 role 和目标 version。原角色或新角色是 super_admin 时 confirm_id 必须等于路径 UUID。成功返回目标 UUID，撤销目标的全部会话 |
| GET /admin/role-events | 按 page、page_size 分页，最新在前。返回 id、actor、actor_id、subject、subject_id、action、version 和 created_at。历史首次指定记录可无版本 |

未登录或已撤权返回 401，越权或本人变更返回 403，目标不存在返回 404，重复角色、版本过期或争锁返回 409，角色或确认编号无效返回 422。冲突后须重新读取，禁止自动重放。

- 超级管理员新建或修订退回的工具投稿必须附 publication，其他账号不得附带。投稿名和核验原址须匹配，verified 为 true。新建携带 Idempotency-Key。成功返回投稿编号，在本人投稿中获取 tool_id。列表与详情的 exempt 表示当前版本由原作者免审核验，跳转仍校验版本和上架状态。
- 本人旧待审工具在 POST /admin/tool-submissions/{id}/reviews 提交 action=exempt、version、reason 和完整 publication。本人待审招募在 POST /admin/recruitments/{id}/reviews 提交 action=exempt、version、revision 和 reason。两者只转换单项当前版本。已下架、他人内容或旧修订不能借此发布。
- 招募响应 own_revision 表示当前用户同时是创建者、编辑者和队长。新建和重要编辑由后端判断授权。review 或投稿 state 的 exempt 与 approved 分开显示。普通审核必须由独立管理员执行。

## 已实现的账号接口

下表省略 /api/v1。写入要求精确匹配 PUBLIC_ORIGIN 的 Origin，提交字段使用 JSON，拒绝未知字段。登录前的入口不要求会话。需要会话时发送 HttpOnly Cookie，受保护写入另带从 GET /me 获取的 X-CSRF-Token。生产用 __Host-ca_session，本机 HTTP 开发用 ca_session_dev。

| 方法与路径 | 输入与访问条件 | 成功结果 |
|---|---|---|
| POST /auth/codes | email、purpose（register 或 reset）。同一邮箱两种用途共用 60 秒发送间隔。 | 202 空响应。仅符合条件时异步发信，不承诺已送达。 |
| POST /auth/register | email、code、password、nickname、可选 avatar_consent（默认 false）。 | 201 空响应，需登录。 |
| POST /auth/login | email、password。 | 204，Set-Cookie。身份取自服务端会话。 |
| POST /auth/password-resets | email、找回用途的 code、new_password。 | 204，撤销该账号全部会话。 |
| POST /auth/logout | 当前会话及 CSRF 头，无必填正文。 | 204，撤销当前会话并清除 Cookie。 |
| GET /me | 当前会话。 | 200，data 包含 id、nickname、role、email_verified、avatar_consent、avatar_path 和 csrf_token。 |
| PATCH /me | 本人会话及 CSRF 头，nickname 和 avatar_consent 至少一个。 | 200，返回更新后的本人资料。 |
| GET /avatars/{key} | 公开读取有效 UUID 缓存键。 | 200，image/jpeg。过期、撤回、账号不可用、无此键均为 404。 |

邮箱仅允许数字 QQ 邮箱，密码 12–128 字符，验证码为六位字符串，昵称 1–24 字符。邮箱验证不授予学籍资格。avatar_path 为空时前端使用默认图。客户端不得持久化认证数据。账号接口沿用统一错误体，401 表示凭据无效或会话过期，403 表示来源或 CSRF 校验失败，422 表示字段或验证码无效，429 提供 Retry-After 建议等待秒数。详情见 [安全设计](SECURITY.md)。

## 阶段 5 协会与报名

路径均加 /api/v1。活动 id 为公开 UUID。所有受保护写操作包括导出均验证会话、Origin 与 X-CSRF-Token。时间传带时区的 RFC 3339，响应以数据库为准。成功响应为 200，除 CSV 外使用 data 封装。

| 方法与路径 | 输入与输出 |
|---|---|
| GET /club | 公开简介、方向、招新状态、步骤、通知渠道和可选 HTTPS 链接。 |
| GET /activities | items、retrospective。最多 6 项近期活动，空时回退到最多 3 项含回顾的已结束活动。 |
| GET /activities/{id} | id、activity、server_time、state。草稿 404。state 取 none、upcoming、open、closed。外链仅 open 返回，活动结束前不公开回顾。 |
| GET /activities/{id}/registration | 登录用户的站内回执，仅返回 submitted_at，未提交或已过保存期限为 null。 |
| POST /activities/{id}/registration | 按当前 version、consent 为 true 及题序提交 answers。返回本人提交时间。超时先查回执。 |
| GET、PUT /admin/club | 管理员读取和整份更新资料，提交读取的 version。 |
| GET、POST /admin/activities | 管理员按 page 从 1 起，每页 20 条含草稿，按编号倒序。创建传 version=0。管理对象含 id、activity、locked、registrations。 |
| GET、PUT /admin/activities/{id} | 管理员读取及更新。提交最新版本和完整活动，published 控制发布或撤回。 |
| POST /admin/activities/{id}/export | 管理员下载站内表单 CSV，含列名、UTF-8 BOM、CRLF，多选以顿号连接。按报名编号升序，含撤回发布前的有效报名。导出开始即记录审计，传输失败须重新下载。 |

mode 取 form、external 或 none。form 设 1–12 个问题，每题 label、kind、required、options。text 的选项为空数组，single 和 multiple 设 2–8 个互异选项。简答至多 300 字。external 必填已核验的 signup_url，其他方式传空串。非表单模式 questions 传空数组，none 的报名起止均为 null。完整字段见 [OpenAPI](openapi.json)。

以下示例依次提交单选、多选和一道留空的选填题。

```json
{"version":1,"consent":true,"answers":[["刚入门"],["前端","后端"],[]]}
```

401 重新登录，403 检查角色或安全校验，404 检查活动可见性。409 涵盖版本冲突、结构锁定、重复、关闭或导出过期，应刷新活动与本人回执。422 需纠正输入，429 等待当前导出完成。故障不自动重放写操作。

## 组队模块与行程

| 接口（/api/v1） | 权限与约束 |
|---|---|
| GET /team-modules | 公开已启用分类，按 position、创建编号排序。每项含 code、name、description、position、enabled、version。 |
| GET /admin/team-modules | 管理员可见全部分类。 |
| POST /admin/team-modules | 管理员、CSRF 和 Idempotency-Key。name 1–12 字，不可重复或使用“全部”。description 可为空，最多 100 字。position 为 0–9999 的整数，enabled 为布尔值。返回新分类 UUID 字符串。 |
| PUT /admin/team-modules/{code} | 管理员、CSRF，提交同上四字段和当前 version。成功返回稳定代码。版本冲突、重名返回 409 STALE_VERSION、DUPLICATE_MODULE。 |

行程沿用 /teams。category 为 carpool 时必须提供 ride（origin、destination 为不同公共地标，各 1–24 字，mode 为 taxi 或 car，cost 为 null 或 0–999 的整数）。capacity 2–7，deadline 为 RFC 3339 出发时间。tasks 为 1–300 字行程备注，页面留空时使用群内确认提示。服务端派生 title、skills、schedule。编辑携带 version。行程锁定返回 409 RIDE_LOCKED。普通招募不得携带行程对象。

GET /teams?category=carpool 可组合 origin、destination、day（北京时间 YYYY-MM-DD）、mode、q 与分页，按最近出发优先。列表与详情附 module_name、module_enabled、ride。申请拼车必须提交 ride_revision 与详情的 revision 一致，过期版本返回 409 STALE_VERSION。申请列表以 carpool 布尔值区分行李及留言。分类停用时发布、编辑、重开、申请、批准返回 409 MODULE_DISABLED。登录、权限和表单错误沿用 401、403、422。

## 组队接口约定

以下已开放的组队接口共用 /api/v1 前缀。群聊、工具见下文，通用治理为后续目标。

- 单条返回 data，列表 data 数组加 meta（page、page_size、has_more、as_of）。默认 1 页、每页 12，上限 50。最新优先，同值按 ID 稳定排序。q 最多 64 字，大小写不敏感的字面子串，category 与之取交集。聊天和通知用游标。时间 ISO 8601 UTC，输入带时区。公开 ID 为不透明字符串。
- 登录使用 Cookie，写入附 X-CSRF-Token。创建招募、申请、评论和举报须 UUID 格式的 Idempotency-Key。同用户同操作的键保存至少 24 小时，过期分批清理。更新和审批带 version，审核另附 revision 或轮次。相同键同内容重放返回已有编号，异体 409。身份只取会话，不接受客户端指定所有者、缺额、审核状态、成员身份。JSON 初始上限 64 KiB，拒绝未知字段和媒体类型。
- 组队写入成功均为 200，data 为资源 UUID。按需从详情取最新版本。动态敏感响应 no-store。公共作者仅返回 id、nickname、avatar_path。公开招募含计算所得 vacancies、capacity、member_count、状态和时间，不返回成员名册、邮箱、申请或群凭证。

## 阶段 6 已开放的业务端点

同一行内 GET、POST 等分别对应所列动作。除公开读取及认证入口外均要求登录。具体权限由 [权限矩阵](SECURITY.md) 限定。

| 方法及路径 | 输入、输出与授权 |
|---|---|
| GET /teams、/teams/{id} | 公开列表只取可申请项，按发布时间倒序。category 使用 /team-modules 返回的代码，q 查标题、技能和任务。详情提供状态、版本和可用动作。 |
| GET /teams/{id}/comments | 公开，置顶优先，分页根评论。root_id 查二级，含点赞计数。 |
| POST /teams、PATCH /teams/{id} | 普通招募填写标题、类别、容量、技能、任务、时间、截止。返回固定编号。容量 2–100，时间须在未来。后者仅队长，可改重要内容并触发后审。 |
| GET /me/teams，POST /teams/{id}/close、/teams/{id}/reopen、/teams/{id}/transfer、/teams/{id}/dissolve | 我的队伍及状态。队长管理，转让指定目标成员，解散二次确认。 |
| POST /teams/{id}/applications，GET /me/applications，POST /applications/{id}/withdraw | intro、skills、reason 各 1–1000 字，提交、查本人、撤回。 |
| GET /teams/{id}/applications，POST /applications/{id}/decision | 仅当前队长。approve / reject，带版本，审批结果和通知事务写入。 |
| GET /teams/{id}/members，POST /teams/{id}/leave，DELETE /teams/{id}/members/{member_id} | 仅当前成员读本队名册或本人退出。队长移除他人。 |
| POST /teams/{id}/comments，DELETE /comments/{id}，PUT /comments/{id}/pin | body 1–1000 字和可选 reply_to。仅本人删除，队长设 pinned 布尔值。 |
| PUT、DELETE /comments/{id}/like | 幂等点赞与取消。 |
| GET /notifications，PUT /notifications/{id}/read | 本人站内通知及已读。before 使用上一批末条通知 UUID，每批至多 12 条。重复标记安全。 |
| POST /reports、GET /me/reports | team_id、revision、可选 comment_id 和 explanation。限制同人对同一版本同一目标的未结举报。本人查询仅返回进度和处置摘要。 |
| GET /admin/recruitments，POST /admin/recruitments/{id}/reviews | 独立管理员查看，待审优先。version、revision、普通审核 action 为 approve 或 remove，reason 为 1–300 字。 |
| GET /admin/reports，POST /admin/reports/{id}/resolution | 原编号进入阶段 9 统一队列。结案前需要领取，具体约束见下文。 |

名册为最多 100 人的数组。队长查看待审批申请按最早提交优先。时间字段用 RFC 3339。申请与招募管理使用各自 version，审核时再比对 revision。正文触发安全规则返回 422 UNSAFE_CONTENT。普通用户不能通过审核路由读取受限内容。

## 阶段 7 群聊接口

下表省略 /api/v1。均要求登录，写入校验 Origin 和 X-CSRF-Token。队伍、房间、成员期间、案件均用 UUID。序号以十进制字符串返回。管理员身份不增加群权。

| 方法与路径 | 输入、结果与冲突 |
|---|---|
| GET /rooms | 返回 rooms 和未读站内通知数 notifications。每项含 id、team_id、membership_id、title、captain、member_count、version、announcement、announcement_version、join_seq、last_read_seq、last_seq、unread、muted_until。 |
| GET /rooms/{id}/messages | 客户端传当前 membership_id。可选 before_seq 或 after_seq，不可同时传。无游标取最新，limit 默认 30、上限 50。返回 items 升序、more、high 和 membership_id。仅本次入队后的 90 天窗口，已隐藏消息正文为空。 |
| PUT /rooms/{id}/announcement | 队长提交 version 取自 announcement_version，body 最长 500 字，空串清除。版本冲突重读。 |
| PUT /teams/{id}/members/{member_id}/mute | 队长提交队伍 version 和 minutes，1–10080 分钟禁言，0 解除。只允许操作其他有效成员期间。 |
| POST /rooms/{id}/messages/{seq}/reports | membership_id 和 kind，取 fraud、contact、abuse、other 之一。仅举报可见的他人消息，成功返回案件 UUID。不可举报目标返回 404，同一人重复举报返回 409。 |
| GET /me/chat-reports | 本人最近 50 条，限案件编号、类别、创建时间及处理结果。不给出证据、群成员和消息正文。 |
| GET /ws | 同源 Cookie、Origin、campus.v1，101 后 5 秒内完成 auth。命令、关闭码与恢复见[实时协议](WEBSOCKET.md)。 |

## 阶段 8 工具分享

下表路径均加 /api/v1。除模块列表外，列表支持 page 和 page_size（默认 12，最多 50）。写入均须登录、同源 Origin 和 X-CSRF-Token。首次投稿和新建反馈还要求 Idempotency-Key，同键重试必须保持请求体一致。管理操作须 admin 角色并执行回避检查。

| 路径与操作 | 约束 |
|---|---|
| GET /tool-modules | 无需登录，按 position、创建编号返回启用模块。含 code、name、description、position、enabled、version。 |
| GET /admin/tool-modules | 含已停用项及每项的 tool_count，包含已下架工具。 |
| POST /admin/tool-modules | 必须携带 Idempotency-Key。name 1–12 字，不能为“全部”，description 最多 100 字，position 0–9999，enabled 布尔值。返回稳定代码。 |
| PUT /admin/tool-modules/{code} | 提交上述字段及 version。重名或版本冲突返回 409。 |
| DELETE /admin/tool-modules/{code}?version=N | 仅删除空分类。409 TOOL_MODULE_IN_USE 表示存在关联工具。 |
| GET /tools | 仅启用模块中的上架项。category 使用 GET /tool-modules 返回的 code。卡片和详情含 module_name，详情另含 module_enabled。q 最长 64 字，按名称、用途、标签做不区分大小写的字面子串查询。featured=true 只看推荐。按推荐位、核验时间倒序、编号排列。 |
| GET /tools/{id}、GET /tools/{id}/visit?version=N | 详情含当前版本、核验日期、指南和网址。外跳要求版本仍匹配，返回 303 和核验原址。隐藏项或过时跳转返回 404，不提供 Location。 |
| POST /tool-submissions、GET /me/tool-submissions、PUT /me/tool-submissions/{id} | name、url、experience。本人查看进度。只允许退回后携带当前 version 修订重提。 |
| GET /admin/tool-submissions、POST /admin/tool-submissions/{id}/reviews | 待审及查重。提交 version、reason 与 action，普通审核取 return 或 approve。批准与免审须附 publication，原址须与本轮投稿一致。 |
| GET /admin/tools、PUT /admin/tools/{id} | 管理可经办的条目。提交 version、reason，action=save 须带 publication，更新或恢复上架。action=unlist 下架并释放推荐位。 |
| POST /tools/{id}/feedback、GET /me/tool-feedback | 提交所见 version 和 problem，最多 300 字。本人列表返回编号、名称、时间和结果。 |
| GET /admin/tool-feedback、POST /admin/tool-feedback/{id}/resolution | 比对反馈时和当前地址。传当前条目 version 和 outcome（1–300 字）。action=resolve 结案，unlist 仅在反馈与条目版本一致时下架并结案。 |

publication.category 必须引用当前启用的模块。不存在返回 422，已停用返回 409 TOOL_MODULE_DISABLED。停用模块下的工具详情与跳转返回 404。

publication 含 name（60 字内）、url（HTTPS，最多 1200 字节）、summary（100 字内）、category、tags（1–6 个，每个至多 20 字，忽略大小写去重）、scenario（300 字内）、steps（600 字内）、fee（40 字内）、requires_login、featured_rank（空或 1–3）和 verified=true。

地址被拒绝返回 422 INVALID_TOOL_URL。409 DUPLICATE_TOOL、RANK_TAKEN、FEEDBACK_PENDING 分别提示同址已存在、推荐位冲突和已有待处理反馈。STALE_VERSION 要求重读和确认，不能覆盖新决定。

## 阶段 9 反馈与治理

均使用 /api/v1 前缀，所有写入要求同源 Origin、会话 Cookie 和 X-CSRF-Token。后台路由限管理员，按案件当事人与队伍历史回避。列表沿用 page 和 page_size。除提交反馈外，写操作都要提交当前案件 version。客户端在写入完成后重新加载。

| 路径与操作 | 约束 |
|---|---|
| POST /feedback | 需 Idempotency-Key。仅 explanation 为其他异常或申诉。附 team_id、revision、可选 comment_id 时举报对应作者。每人每 10 分钟最多 10 次新请求，禁止直接指定 user_id。 |
| GET /me/feedback | 本人 items、has_more、muted_until。记录仅含 id、topic、assigned、created_at、outcome。工具失效见 /me/tool-feedback。 |
| GET /admin/reports | 可领取与本人经办的未结案件，逾期优先。领取前不返回问题说明、昵称和摘录。消息案件始终不含消息正文。 |
| POST /admin/reports/{id}/assign | action 为 claim 或 release。自领或交回。重新领取、交回使旧版本失效。 |
| POST /admin/reports/{id}/evidence-access | purpose 取 verify（核对违规）或 risk（风险评估）。仅在有效复核期内且经办人匹配时返回 body、sent_at。每位经办人每分钟最多 20 次。 |
| POST /admin/reports/{id}/review | 已到复核期限的消息案，purpose 取 pending（仍待核验）或 appeal（申诉复核）。登记后复核期延长 30 天，版本递增。 |
| POST /admin/reports/{id}/resolution | action 取 dismiss（核查未发现违规）、resolve（记录结果）、remove（隐藏原内容）。reason 为 1–300 字可公开结果。resolve 或 remove 可携带 sanction，mute 需 minutes 取 1–10080，ban 不传期限。消息处罚或隐藏须同一经办人在当前案件版本完成取证。 |
| GET /admin/sanctions、POST /admin/sanctions/{id}/revoke | 查看有效处罚，按处罚编号、案件 version 和 reason 解除。解除封禁后须重新登录。 |
| GET /admin/case-events | 经回避过滤的结构化案件事件，按最新操作优先。无证据、用户说明、处理正文和凭据。 |

403 ACCOUNT_MUTED 表示账号禁言。未获指派、涉案或未完成取证时禁止查阅或处罚。409 STALE_VERSION 表示案件已流转或原目标过时。过时目标可记录核查结果，禁止影响新版本。审计失败不返回证据，处置事务回滚。

## 业务异常规划

错误结构为 error.code、error.message、可选 error.fields 和 request_id，头 X-Request-ID。拒绝回显数据库、验证码和消息正文。

| HTTP | 场景和前端行为 |
|---|---|
| 400 / 413 / 415 / 422 | 请求格式、体积、媒体或字段无效。保留非敏感输入，定位字段。 |
| 401 / 403 / 404 | 会话失效、禁言或 CSRF 错误、资源不可见。清私有缓存或提示权限，不透露私群存在。 |
| 409 | TEAM_FULL、ALREADY_MEMBER、APPLICATION_PENDING、STALE_VERSION、DEADLINE_PASSED、DUPLICATE_TOOL、KEY_REUSED。刷新比对，禁止静默覆盖。 |
| 429 / 500 / 503 | 按 Retry-After 退避，内部失败展示请求编号，分区重试。超时重试沿用幂等键。 |
