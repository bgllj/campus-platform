# 群聊实时协议 v1

阶段 6 已创建 chat_rooms，加入时将当前房间末序号同时写入成员的 join_seq 和 last_read_seq。退出或移除结束本次成员期间，解散同时归档房间。当前无 WebSocket 路由，通知从 HTTP 读取。

目标协议，阶段 7 实现。Axum 提供 GET /api/v1/ws，同源 WSS，子协议 campus.v1。升级前核对 Origin 精确白名单、有效 Cookie 会话、封禁及连接上限。拒绝缺 Origin、跨站、错误协议和 URL 凭证。升级后先发送 hello 告知心跳和限制，客户端取得登录态及绑定到会话的 CSRF 值，在首个 auth 帧发送，5 秒未完成则关闭。认证前不能订阅或读消息。禁止记录帧正文和凭据。

## 帧与投递

UTF-8 JSON 文本帧，拒绝二进制，帧和重组后消息上限均初拟 8 KiB，正文最多 1000 字。ID 与序号用字符串，时间 UTC。每条命令带 request_id，发送另带重试不变的 client_id。以下为协议样例。

```json
{"type":"message.send","request_id":"req-1","room_id":"r1","client_id":"c1","data":{"body":"周六可以一起调试吗？","quote_seq":"18"}}
```

```json
{"type":"message.created","room_id":"r1","seq":"19","data":{"author":{"id":"u1","nickname":"小林"},"body":"周六可以一起调试吗？","quote_seq":"18","sent_at":"2026-12-27T10:30:00Z"}}
```

| 命令或事件 | 语义与失败处理 |
|---|---|
| auth → ready | 绑定会话及用户。失败 4401，封禁 4403。登录或重置密码后重建连接。 |
| room.subscribe / room.unsubscribe | 传 room_id、after_seq。订阅校验活跃成员期间和房间状态。先注册有界缓冲再读取高水位，重放至该点，再合并缓冲并按序去重。过大缺口返回 sync.required，由 HTTP 分页补齐后续订。 |
| message.send → ack | 校验会话、成员、禁言、风控、引用和频率。锁房间写消息及顺序号，提交后 ack 返回 client_id、seq 和时间，向在线有效成员发 message.created。同键同体只返回原 ack，冲突返回 KEY_REUSED。 |
| room.read → ack | 只推进本人成员期间的已读序号，不超过可见高水位。并发多端取最大值，退群后拒绝。 |
| room.updated、message.hidden、notification.created | 群公告、消息隐藏或申请结果变动，通知只带标识。未打开房间发 room.unread 提示，不推正文。重连从 HTTP 刷新公告、未读和通知。 |
| room.revoked、session.revoked | 移除、退出、解散取消对应订阅并丢弃队列，其他群仍可用。注销或封禁关闭整条连接。事件仅作提示，服务端强制撤权。 |
| error | 含 request_id、code、可选 retry_after_ms。NOT_MEMBER、MUTED、CONTENT_BLOCKED、INVALID_QUOTE、RATE_LIMITED 等不写库。错误不泄露其他群的存在或正文。 |

## 恢复与资源边界

- 房间按 seq 排序。推送允许重复，客户端以房间和 seq 去重，按连续收到的最后序号补读。缺口或心跳发现高水位落后时按 after_seq 回放，翻旧记录用 before_seq。两者互斥，默认 30、最多 50。过期、隐藏和撤回记录用安全占位或返回最早可用游标，避免不断补洞。引用只返回当前仍能看见的同群内容。
- 已提交但 ack 丢失时以原 client_id 重试。服务重启先退避加抖动重连，初拟 1 至 30 秒，重新鉴权、订阅和同步。提交后广播失败不撤销数据库写入，通知由 REST 补查。数据库不可用时停止接受写入，不能确认权限则停止投递。
- 初拟每账号 3 条连接，每条 16 个活跃订阅、64 个排队事件且累计不超 128 KiB。每 25 秒 Ping，连续两次无响应断开。过载断开慢消费者 1013，协议违规 1008，过大 1009，重启 1012。账号和房间速率分开限流。
- 退出、移除、封禁和解散须经过 [撤权门控](ARCHITECTURE.md)，每条下行写出前校验本次成员期间。并发测试同时覆盖正在补历史、待写队列、其他设备、退群再加入及跨房间伪造引用。
