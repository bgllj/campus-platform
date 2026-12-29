# 群聊实时协议 v1

阶段 7 的 [Axum 服务](../backend/src/chat/socket.rs)与 [Pinia 客户端](../frontend/src/lib/chat.ts)使用同源 GET /api/v1/ws 和子协议 campus.v1。生产使用 WSS。每个登录标签页复用一条连接。HTTP 历史、公告、禁言、举报接口见 [API](API.md)。

## 连接和鉴权

1. 升级前核对唯一且精确匹配的 Origin、有效 Cookie 会话、账号、协议及连接配额。拒绝查询串，禁止在 URL 或子协议内传凭据。登录页通过 GET /api/v1/me 取得会话绑定的 csrf_token。
2. 101 后先收 hello，包含 heartbeat_ms、max_bytes 和 max_text。客户端 5 秒内发送 auth，带 request_id 与 csrf_token。服务端重新鉴权并返回 ready，客户端刷新房间列表后订阅。验证前无房间内容。任何日志禁止写入正文及凭据。
3. 命令为 UTF-8 JSON 文本，单帧与重组上限各 8192 字节。拒绝二进制。request_id 为 1–64 个 ASCII 字母、数字、下划线或连字符。房间、成员期间、客户端消息标识均用 UUID。序号用十进制字符串，时间用 RFC 3339。

## 示例

```json
{"type":"room.subscribe","request_id":"r1","room_id":"00000000-0000-4000-8000-000000000001","membership_id":"00000000-0000-4000-8000-000000000002","after_seq":"18"}
```

```json
{"type":"message.send","request_id":"r2","room_id":"00000000-0000-4000-8000-000000000001","client_id":"00000000-0000-4000-8000-000000000003","data":{"body":"周六可以一起调试吗？","quote_seq":"18"}}
```

```json
{"type":"ack","request_id":"r2","room_id":"00000000-0000-4000-8000-000000000001","client_id":"00000000-0000-4000-8000-000000000003","seq":"19","sent_at":"2026-12-27T10:30:00Z"}
```

## 消息与状态

| 命令或事件 | 含义 |
|---|---|
| message.hidden | 服务端处置消息后向仍有权访问该房间的在线客户端发送 room_id，无原文或作者信息。当前会话清空已有消息缓存、通过 HTTP 重取历史并重新订阅，隐藏消息和引用不再显示原文。 |
| room.subscribe → ack | 带 room_id、after_seq 和客户端已知的 membership_id。服务端核准当前期间，限制起点不早于 join_seq，拒绝超过末序号的游标。返回 membership_id、high，再按序补推。 |
| room.unsubscribe → ack | 仅带 room_id 和请求标识。撤销当前连接的订阅，不改变成员身份。 |
| message.send → ack | 必须已订阅。正文去首尾空白后 1–1000 字，引用可省略或置 null。只允许引用同房间本期间可见的更早消息。锁队伍后分配房间序号，事务提交后才确认和通知。相同期间内同 client_id、同内容及引用返回原确认，异体报 KEY_REUSED。 |
| message.created | 按 room_id、seq 投递。data 与历史中的 Entry 相同。仅原发送期间可见 client_id。引用按接收方权限读取，节选最多 100 字，不可见则 quote 为空。 |
| room.read → ack | 提交 room_id、seq。不能早于加入边界或超过订阅已同步位置。并发已读取最大值。前端仅在可见页面读到底部时上报。 |
| room.unread、room.updated、notification.created | 未打开群只发群标识，不含正文。公告、成员与计数变化发刷新提示。客户端从 GET /rooms 与 GET /notifications 取权威结果。 |
| room.revoked、session.revoked | 对应房间移除订阅并清屏，其他群不受影响。会话失效关闭整条连接并重查登录。提示不能替代后端逐帧鉴权。 |
| error | 有 request_id、code，限流时含 retry_after_ms。可用错误码有 NOT_MEMBER、MUTED、CONTENT_BLOCKED、INVALID_QUOTE、KEY_REUSED、RATE_LIMITED、INVALID_COMMAND。错误不返回正文或内部异常。 |

## 断线和资源边界

- 初次加载用 HTTP 取最近记录和 high 后订阅。回放不超过 50 条。超过上限或序号不连续时取消该订阅并返回 sync.required 和 after_seq。客户端用 GET /rooms/{id}/messages 分页向后补读，按本期间和序号去重，more 为假时采用 high，跳过过期区间再订阅。切队或撤权使旧请求失效。
- 发送确认丢失可用原 client_id 和新 request_id 重试。正文仅驻页面内存。重连前核对房间与期间，重试间隔按 1、2、4 秒增长，基数最多 30 秒，附加 ±20% 抖动。服务重启后从库恢复。
- 每 25 秒发 Ping、复查会话和成员并发送 heartbeat。连续两次未响应断开。前端等待首帧上限 10 秒，65 秒无数据触发重连。协议违规用 1008，超限帧用 1009，服务重启尝试 1012，过载或服务不可用 1013，会话或权限失败 4401、4403。传输层直接中断可能收不到关闭码。
- 全实例 256 条连接，单账号 3 条，单连接至多 16 个订阅。每账号每分钟至多 30 次升级，每 10 秒至多 180 条命令。发送限制为每 10 秒每账号 20 次、每房间 100 次。
- 每连接队列至多 64 个无正文提示，溢出丢弃积压并断开。实际写出消息时重新核对账号、会话和期间，持行锁的单帧写入限时 300 毫秒。详见[撤权设计](ARCHITECTURE.md)。无法确认权限时中断投递。

账号禁言与群内禁言按较晚的有效期限控制发言。禁言、解除触发房间摘要刷新。账号封禁撤销全部会话并唤醒连接，session.revoked 后客户端清空私有状态。解除处罚不重建失效会话。
