# REST API 契约草案

基路径 `/api/v1`，同源 HTTPS，UTF-8 JSON。方法和路径为设计清单，尚无在线端点。实现时用 utoipa 从 Rust DTO 和路由注解生成 OpenAPI，CI 校验状态码、可选字段、枚举、权限和文档差异。若身份方案改选，先修订认证端点。

## 约定

- 字段 snake_case。ID 为十进制字符串，时间使用带偏移的 ISO 8601，响应统一 UTC，日期输入必须显式携带时区。服务端时间决定状态。
- 单条返回 data，列表返回 data 数组和 meta，含 page、page_size、has_more、as_of。默认第 1 页、每页 12 条，上限 50，暂限 1000 页，越界 422。取多一条判定下一页。相同排序值按 id 同方向稳定排序。内容变化时允许跨页位移。
- q 去首尾空白，最多 64 字，空值表示不限，按字面子串查找，英文忽略大小写。category 单选，与 q 取交集。队伍枚举 competition / project / study，工具枚举 development / contest / collaboration。未知字段、枚举和排序值拒绝。
- 已登录写入需会话及 X-CSRF-Token。首次投稿和举报另传 Idempotency-Key，值为 UUID。首次创建 201 和 Location，同键同参数重放返回 200 和同一编号，不回放敏感字段。更新及审核请求体带 version，反馈处置另带 target_version。首建协会单例传 version 为 0。
- 成功读取或更新 200，无正文操作 204，已受理邮件操作 202。错误体包含 error.code、error.message、可选 error.fields 和 request_id。响应头 X-Request-ID。动态响应禁止共享缓存，联系字段和认证信息使用 no-store。

**示例**　提交无效招募时返回 HTTP 422。以下仅展示协议格式。

```json
{
  "error": {
    "code": "VALIDATION_FAILED",
    "message": "请检查招募信息",
    "fields": {"vacancies": "首次发布至少需要 1 个名额", "deadline": "截止时间须晚于当前时间"}
  },
  "request_id": "00000000-0000-4000-8000-000000000001"
}
```

## 公开读取

| 方法与路径 | 输入与默认排序 | 响应要点 |
|---|---|---|
| GET /club | 无 | 协会名、简介、方向、步骤、招新状态、公开联系方式、通知说明与可选链接。未配置时 data 为 null。 |
| GET /activities | mode=home，或 upcoming / recap，分页 | home 取未结束的已发布活动，若一条也没有才取已发布回顾。meta 标记实际分组。近期按开始升序，回顾按结束降序。 |
| GET /teams | category、q、page、page_size，sort=newest | 仅招募中，按首次通过时间倒序。标题、技能、任务匹配 q，类别仅用于独立筛选。卡片含 id、标题、类别、技能、缺额、协作时间、截止、版本。 |
| GET /teams/{id} | 固定编号 | 招募中补任务、已有数、更新时间、联系类型与值。终止时仅状态摘要。待审或退回 404。 |
| GET /tools | category、q、featured、page、page_size | 仅上架。q 匹配名称、用途和标签。默认收录时间倒序，featured=true 只取有推荐位者，按位升序。卡片含编号、名称、用途、费用、类别和标签。 |
| GET /tools/{id} | 固定编号 | 补充入门指南、登录要求、核对时间、原始地址和版本。下架只返回编号、名称和状态。 |
| GET /health/live、GET /health/ready | 探针 | 进程和限时数据库就绪检查分离，200 或 503，无环境详情。 |

活动输出标题、起止、地点、条件、报名截止、状态、文字说明、可用报名入口、可选组队关键词和回顾。先判断结束，再判断报名截止，再判断链接。无可用链接时不返回 URL。首页分别请求 /teams?page_size=3 和 /tools?featured=true&page_size=3。队长联系方式不会出现在列表或活动预览。

## 身份与个人操作

| 方法与路径 | 权限与请求 | 返回或行为 |
|---|---|---|
| POST /auth/register、POST /auth/verification-requests | 访客，邮箱 | 202，统一提示检查邮箱，防止账号枚举 |
| POST /auth/verify | 一次性验证令牌和新密码 | 204，消费令牌并激活 |
| POST /auth/login | 邮箱、密码 | 200，设置会话，返回角色、用户编号、CSRF 令牌 |
| POST /auth/logout | 登录及 CSRF | 204，撤销当前会话并清 Cookie |
| POST /auth/password-reset-requests、POST /auth/password-resets | 邮箱申请，令牌和新密码完成 | 分别 202 和 204，完成后撤销原会话 |
| GET /me | 登录 | 用户编号、角色、账号状态和当前 CSRF 令牌，禁止缓存 |
| POST /teams | 登录，招募表单、公开同意、幂等键 | 201，固定编号、pending 和 version |
| GET /me/teams、GET /me/teams/{id} | 本人，可筛审核状态，按更新倒序 | 进度、本人原稿、退回原因、可执行操作和版本 |
| PUT /me/teams/{id} | 本人，returned 全量重提及 version | 原编号、pending 和新版本 |
| PATCH /me/teams/{id}/vacancies | 本人，仅 vacancies、version | 返回缺额、状态、新版本 |
| POST /me/teams/{id}/close | 本人，version | 返回 closed 和新版本 |
| POST /tool-submissions | 登录，name、original_url、experience 和幂等键 | 201，投稿编号和进度 |
| GET /me/tool-submissions、GET /me/tool-submissions/{id} | 本人，按更新倒序 | 原稿、进度、退回原因及获准后的工具编号 |
| PUT /me/tool-submissions/{id} | 本人，returned 原稿修订及 version | 原编号重提 |
| POST /reports | 登录，目标类型、编号、所见版本、description、幂等键 | 201，反馈编号和状态。目标必须仍可见，工具名和链接从服务端读取。 |

## 维护端

以下路径均在 `/api/v1/admin` 下，仅维护者。列表支持分页，队列默认按提交时间升序。私有详情可读审核所需的原稿、历史和当前版本，排除多余账号信息。

| 方法与相对路径 | 请求和行为 | 关键失败 |
|---|---|---|
| GET /club、PUT /club | 读或保存单例资料及 version | 缺兜底渠道、版本冲突 |
| GET /activities、GET /activities/{id}、POST /activities、PUT /activities/{id} | 列表、编辑、新建和全量更新，published 控制发布与撤下 | 时间或参加方式非法 |
| GET /teams、GET /teams/{id} | 按 review_state 查询，详情含授权群入口 | 禁止无关人员查看 |
| POST /teams/{id}/reviews | decision 为 approve 或 return，version，退回必填 reason | 自审、重复决定、过期通过 |
| POST /teams/{id}/close | version 和处理理由 | 已关闭或版本落后 |
| GET /tool-submissions、GET /tool-submissions/{id} | 按 review_state 筛选，含查重提示 | 重复待人工核对 |
| POST /tool-submissions/{id}/reviews | 同审核字段，通过时附完整工具资料与人工核对确认 | 重复网址、缺项或自审 |
| GET /tools、GET /tools/{id}、PUT /tools/{id} | 查询、修改说明、换链、上架、下架、推荐位和版本 | 地址或位置冲突，换链及恢复须重新核对 |
| GET /reports、GET /reports/{id}、POST /reports/{id}/resolution | 按状态查队列、看快照、提交处理说明及版本。操作可选驳回、核实无须变更、修链、下架或关闭招募。 | 旧目标版本、类型不符、重复结案 |

## 校验与错误词汇

草拟限制用于统一前后端，阶段 1 对照体验调整。文本按 Unicode 字符计数。标题、工具名最多 80，简介和用途 200，技能与标签各 1–12 项、每项至多 32，任务、时间说明、体验、指南和反馈各至多 2000，审核理由至多 500，URL 至多 2048。整包暂限 64 KiB。首投必填 title、category、existing_count、vacancies、skills、tasks、schedule、deadline、contact_kind、contact_value、consent。群号用字符串，群链接仅允许经确认的平台。不得将联系方式夹在公开正文，审核需复核。工具完整字段见 [表设计](DATABASE.md)。

| HTTP | 代表错误码 | 客户端动作 |
|---|---|---|
| 400、413、415 | BAD_REQUEST、BODY_TOO_LARGE、UNSUPPORTED_MEDIA | 检查请求格式、体积与媒体类型 |
| 401、403、404 | UNAUTHENTICATED、FORBIDDEN / CSRF_INVALID、NOT_FOUND | 登录后返回原页、提示无权、资源不可见 |
| 409 | STALE_VERSION、STATE_CONFLICT、DEADLINE_PASSED、DUPLICATE_URL、RANK_TAKEN、KEY_REUSED | 保留输入并重新加载比较，按原因处理，禁止静默覆盖 |
| 422 | VALIDATION_FAILED | 按字段展示，定位首个问题 |
| 429 | RATE_LIMITED | 按 Retry-After 提示重试 |
| 500、503 | INTERNAL、UNAVAILABLE | 展示请求编号，局部重试，禁止显示原始错误 |

接口落地后校验每个公开 DTO 的字段白名单，特别检查终止招募和下架工具响应序列化结果，不能只检查按钮。
