import { expect, it } from 'vitest'
import { mergeRows, type Entry } from '@/lib/chat'
import { returnPath } from '@/lib/account'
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
