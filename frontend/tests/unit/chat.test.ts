import { createPinia, setActivePinia } from 'pinia'
import { afterEach, expect, it, vi } from 'vitest'
import { mergeRows, useChat, type Entry, type Room } from '@/lib/chat'
import { returnPath, useAccount } from '@/lib/account'
const row = (seq: string, body: string | null = '内容'): Entry => ({
  seq,
  body,
  author: null,
  sent_at: '2026-03-01T10:00:00Z',
  client_id: null,
  quote: null,
  quote_seq: null,
})
it('合并补读、分页和推送时保留整数精度，并以新占位覆盖已隐藏正文', () => {
  const high = '9007199254740993'
  const result = mergeRows(
    [row(high), row('9')],
    [row('9007199254740992'), row('9', null), row('10')],
  )
  expect(result.map((r) => r.seq)).toEqual(['9', '10', '9007199254740992', high])
  expect(result[0]?.body).toBeNull()
})
it('登录后只回到格式正确的站内群聊地址', () => {
  const room = '/messages/873673aa-9b91-4477-aa26-caa98e057ccd'
  expect(returnPath(room)).toBe(room)
  for (const path of ['//messages/123', '/messages/abc', room + '?token=123', room + '/..'])
    expect(returnPath(path)).toBe('/me')
})

const live: Room = {
  id: 'room',
  team_id: 'team',
  membership_id: 'first',
  title: '小组',
  captain: false,
  member_count: 2,
  version: 1,
  announcement: null,
  announcement_version: 0,
  join_seq: '0',
  last_read_seq: '9007199254740991',
  last_seq: '9007199254740993',
  unread: 2,
  muted_until: null,
}
function currentChat() {
  setActivePinia(createPinia())
  useAccount().profile = {
    id: 'me',
    nickname: '成员',
    avatar_consent: false,
    avatar_path: null,
    email_verified: true,
    role: 'member',
    csrf_token: 'a'.repeat(64),
  }
  const chat = useChat()
  chat.rooms = [{ ...live }]
  chat.selected = live.id
  chat.rows = [row(live.last_seq)]
  chat.subscribed = true
  return chat
}
function respond(rooms: Room[]) {
  vi.stubGlobal(
    'fetch',
    vi.fn().mockResolvedValue(Response.json({ data: { rooms, notifications: 3 } })),
  )
}
afterEach(() => {
  vi.unstubAllGlobals()
})
it('旧摘要保留已推送的未读数并更新其他字段，相同末序号仍可同步其他端的已读', async () => {
  const chat = currentChat()
  respond([{ ...live, last_seq: '9007199254740992', unread: 1, announcement: '新公告' }])
  await chat.refresh()
  expect(chat.room).toMatchObject({ last_seq: live.last_seq, unread: 2, announcement: '新公告' })
  expect(chat.notifications).toBe(3)
  respond([{ ...live, last_read_seq: live.last_seq, unread: 0 }])
  await chat.refresh()
  expect(chat.unread).toBe(0)
  expect(chat.rows).toHaveLength(1)
})
it.each(['撤权', '重新加入'])('%s时清空旧会话，不继承此前的消息和未读', async (action) => {
  const chat = currentChat()
  const rooms =
    action === '撤权'
      ? []
      : [
          {
            ...live,
            membership_id: 'second',
            join_seq: live.last_seq,
            last_read_seq: live.last_seq,
            unread: 0,
          },
        ]
  respond(rooms)
  await chat.refresh()
  expect(chat.selected).toBe('')
  expect(chat.rows).toEqual([])
  expect(chat.subscribed).toBe(false)
  expect(chat.unread).toBe(0)
  expect(chat.rooms).toEqual(rooms)
  expect(chat.revoked).not.toBe('')
})
