import { it, expect, vi, afterEach } from 'vitest'
import {
  beijing,
  localInput,
  toUTC,
  displayDate,
  safeLink,
  answerProblem,
  type Question,
} from '@/lib/club'
import { returnPath } from '@/lib/account'
import { readData } from '@/lib/api'
afterEach(() => vi.unstubAllGlobals())
it('北京时间跨天显示与编辑不受电脑时区影响', () => {
  const iso = '2027-12-31T23:56:00.000Z'
  expect(beijing(iso)).toBe('2028-01-01 07:56')
  expect(localInput(null)).toBe('')
  expect(toUTC(localInput(iso))).toBe(iso)
  expect(displayDate(iso, '2028-01-01T00:00:00Z')).toBe('2028-01-01 07:56 – 08:00')
})
it('分享链接只回跳至原站 UUID 活动', () => {
  const url = '/activities/1b11db33-6337-4ac2-b022-f5faa4647374'
  expect(returnPath(url)).toBe(url)
  for (const value of [url + '/..', url + '?to=example.org', url + '#x', '/activities/../../'])
    expect(returnPath(value)).toBe('/me')
})
it('不跳到非 HTTPS、内网 IP 或含凭据的地址', () => {
  expect(safeLink('https://docs.qq.com/form/page/abc')).toBe('https://docs.qq.com/form/page/abc')
  for (const url of [
    '',
    'javascript:x',
    'https://admin@example.org',
    'http://example.org',
    'https://localhost',
    'https://127.0.0.1',
    'https://a.local',
  ])
    expect(safeLink(url)).toBe('')
})
it('区分必填、选填，提示敏感信息', () => {
  const q: Question = { label: '方向', kind: 'text', options: [], required: true }
  expect(answerProblem({ ...q, required: false }, [])).toBe('')
  expect(answerProblem(q, ['开发'])).toBe('')
  for (const a of ['', '学 号', '１２３ ４５', 'q q', '电子邮箱', 'a'.repeat(301)])
    expect(answerProblem(q, [a])).toBeTruthy()
})
it('导出拒绝非 CSV 响应', async () => {
  const fetch = vi.fn().mockResolvedValue(Response.json({ data: {} }))
  vi.stubGlobal('fetch', fetch)
  const opts = { method: 'POST', csrf: 'test', body: {}, csv: true } as const
  await expect(readData('/api/v1/admin/activities/demo/export', opts)).rejects.toMatchObject({
    status: 502,
  })
  fetch.mockResolvedValue(
    new Response('昵称', { headers: { 'content-type': 'text/csv; charset=utf-8' } }),
  )
  const b = (await readData('/api/v1/admin/activities/demo/export', opts)) as Blob
  expect(b.size).toBe(6)
})
