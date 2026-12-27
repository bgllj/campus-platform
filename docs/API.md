# REST 契约与错误处理

同源 /api/v1，UTF-8 JSON，字段 snake_case。下表是业务目标清单，实际交付以 [进度](PROGRESS.md) 为准。使用 utoipa 从路由注解与 DTO 生成 OpenAPI，CI 对参数、权限、成功和错误响应做差异检查。实时事件另见 [WS 协议](WEBSOCKET.md)。

## 阶段 4 可用的系统接口

本阶段仅改契约版本，沿用阶段 3 的 11 条路径和 12 个操作。页面路由不会自动产生业务接口。

以下四条接口均可匿名 GET，无请求体、路径参数或必填查询参数。响应头包含服务端新生成的 UUID v4 `X-Request-ID` 和 `Cache-Control: no-store`。未知路径返回 404 NOT_FOUND，已知路径不支持的方法返回 405 METHOD_NOT_ALLOWED 并保留 Allow。

| 路径 | 成功响应与依赖 |
|---|---|
| /api/v1/version | 200，`{"data":{"version":"0.4.0"}}`，版本取自 Cargo.toml。 |
| /api/v1/health/live | 200，`{"data":{"status":"ok"}}`，只检查服务能否接收请求。 |
| /api/v1/health/ready | 200 时与 live 同体。2 秒内无法取得连接、执行查询或验证迁移及审计表则返回 503。 |
| /api/v1/openapi.json | 200，直接返回 OpenAPI 3.1 文档，供工具读取。 |

只有 ready 访问数据库。请求编号在失败响应体与响应头中一致。就绪失败示例为

```json
{"request_id":"00000000-0000-4000-8000-000000000001","error":{"code":"UNAVAILABLE","message":"服务暂未就绪，请稍后重试"}}
```

从仓库根目录运行以下命令更新 [OpenAPI 快照](openapi.json)。契约测试对照运行时生成值、快照和路由的实际响应状态，避免文档漂移。

```powershell
cargo run --locked --manifest-path backend/Cargo.toml -- openapi > docs/openapi.json
```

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

## 后续业务接口约定

以下为产品目标，按模块逐阶段实现。

- 单条返回 data，列表 data 数组加 meta（page、page_size、has_more、as_of）。默认 1 页、每页 12，上限 50。最新优先，同值按 ID 稳定排序。q 最多 64 字，大小写不敏感的字面子串，category 与之取交集。聊天和通知用游标。时间 ISO 8601 UTC，输入带时区。公开 ID 为不透明字符串。
- 登录使用 Cookie，写入附 X-CSRF-Token。创建招募、申请、评论、工具投稿和举报须 Idempotency-Key。更新和审批带 version，审核另附 revision 或轮次。相同键同内容重放返回已有编号，异体 409。身份只取会话，不接受客户端指定所有者、缺额、审核状态、成员身份。JSON 初始上限 64 KiB，拒绝未知字段和媒体类型。
- 返回 200 / 201 含 Location / 202 发信受理 / 204 无正文。动态敏感响应 no-store。公共作者仅返回 id、nickname、avatar_path。公开招募含计算所得 vacancies、capacity、member_count、状态和时间，不返回成员名册、邮箱、申请或群凭证。

## 规划业务端点

同一行内 GET、POST 等分别对应所列动作。除公开读取及认证入口外均要求登录。具体权限由 [权限矩阵](SECURITY.md) 限定。

| 方法及路径 | 输入、输出与授权 |
|---|---|
| GET /club、/activities | 公开资料、近期或回顾。活动含报名起止和状态，仅窗口内返回核验链接。 |
| GET /teams、/teams/{id} | 公开列表只取可申请项，按发布时间倒序。category=competition / project / study，q 查标题、技能和任务。详情提供状态、版本和可用动作。 |
| GET /teams/{id}/comments | 公开，置顶优先，分页根评论。root_id 查二级，含点赞计数。 |
| GET /tools、/tools/{id} | 公开已核验项。category=development / contest / collaboration，q 查名称、用途、标签，featured=true 按推荐序。下架旧页无原链。 |
| POST /teams、PATCH /teams/{id} | 标题、类别、容量、技能、任务、时间、截止。返回固定编号和当前修订。后者仅队长，可改重要内容并触发后审。 |
| GET /me/teams，POST /teams/{id}/close、/teams/{id}/reopen、/teams/{id}/transfer、/teams/{id}/dissolve | 我的队伍及状态。队长管理，转让指定目标成员，解散二次确认。 |
| POST /teams/{id}/applications，GET /me/applications，POST /applications/{id}/withdraw | intro、skills、reason 各 1–1000 字，提交、查本人、撤回。 |
| GET /teams/{id}/applications，POST /applications/{id}/decision | 仅当前队长。approve / reject，带版本，审批结果和通知事务写入。 |
| GET /teams/{id}/members，POST /teams/{id}/leave，DELETE /teams/{id}/members/{member_id} | 仅当前成员读本队名册或本人退出。队长移除他人。 |
| PUT /teams/{id}/members/{member_id}/mute，PUT /rooms/{id}/announcement | 队长设置禁言截止或 null 解除，更新纯文本公告。 |
| POST /teams/{id}/comments，DELETE /comments/{id}，PUT /comments/{id}/pin | body 1–1000 字和可选 reply_to。仅本人删除，队长设 pinned 布尔值。 |
| PUT、DELETE /comments/{id}/like | 幂等点赞与取消。 |
| GET /rooms、/rooms/{id}/messages | 当前成员的群和未读数。本次成员期间的历史按 before_seq 或 after_seq 读取，引用不可见则只给占位。 |
| GET /notifications，PUT /notifications/{id}/read | 本人站内通知及已读，按游标加载，重复标记安全。 |
| POST /tool-submissions、GET /me/tool-submissions、PUT /me/tool-submissions/{id} | 名称、原始链接、体验。本人查看进度、退回后重提。 |
| POST /reports、GET /me/reports | kind 为 tool / recruitment / comment / message / user / other。目标、所见版本和说明，按可见性冻结必要证据。仅返回本人进度和处置摘要。 |

## 管理端

以下路径另加 /admin，限管理员。各队列 GET 列表和 GET /{id} 详情，按状态、提交时间分页。正文和证据按职责隔离。管理决定须鉴权、校验版本和理由，写同事务审计。

| 路径与操作 | 约束 |
|---|---|
| GET、PUT /club，GET、POST /activities，GET、PUT /activities/{id} | 资料、活动、回顾，校验起止、链接和兜底渠道。 |
| /recruitments、/tool-submissions，POST /recruitments/{id}/reviews、/tool-submissions/{id}/reviews | 招募按修订批准或下架，工具按轮次通过或退回。拒绝自审和过时决定。 |
| /tools，PUT /tools/{id} | 核验、换链、推荐位、上下架，规范网址唯一。 |
| /reports，POST /reports/{id}/assign、/reports/{id}/evidence-access、/reports/{id}/resolution | 指派、按案访问与结案。证据不进入普通详情。旧版本需重新核实。 |
| POST /sanctions、/sanctions/{id}/revoke、/content-actions | 指定用户禁言、封禁、解除，或按案件隐藏违规内容。无管理员通用聊天历史接口。 |

## 业务异常规划

错误结构为 error.code、error.message、可选 error.fields 和 request_id，头 X-Request-ID。拒绝回显数据库、验证码和消息正文。

| HTTP | 场景和前端行为 |
|---|---|
| 400 / 413 / 415 / 422 | 请求格式、体积、媒体或字段无效。保留非敏感输入，定位字段。 |
| 401 / 403 / 404 | 会话失效、禁言或 CSRF 错误、资源不可见。清私有缓存或提示权限，不透露私群存在。 |
| 409 | TEAM_FULL、ALREADY_MEMBER、APPLICATION_PENDING、STALE_VERSION、DEADLINE_PASSED、DUPLICATE_URL、KEY_REUSED。刷新比对，禁止静默覆盖。 |
| 429 / 500 / 503 | 按 Retry-After 退避，内部失败展示请求编号，分区重试。超时重试沿用幂等键。 |
