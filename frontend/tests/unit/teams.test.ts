import { expect, it, vi, afterEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useAccount, returnPath } from '@/lib/account'
import { risky, useTeamWrite, teamError } from '@/lib/teams'
import { ApiFailure } from '@/lib/api'
afterEach(() => vi.unstubAllGlobals())
it('组队登录后只回到白名单内的详情或编辑页', () => {
  const team = '/teams/ae052bdd-430a-40ad-9dd4-d44b80d27012'
  const event = team.replace('/teams/', '/activities/')
  for (const path of [
    team,
    team + '#apply',
    team + '#discussion',
    event + '#signup',
    team + '/edit',
    '/teams/new',
    '/me/applications',
    '/admin/teams',
  ])
    expect(returnPath(path)).toBe(path)
  for (const path of [
    team + '#signup',
    team + '/edit#apply',
    event + '#apply',
    team + '#discussion?next=//host',
    '//host' + team,
    team + '/../login',
    team + '?next=//host',
    team + '/',
  ])
    expect(returnPath(path)).toBe('/me')
})
it('拦截常见引流和转账话术，允许技术名词', () => {
  for (const text of [
    'Ｑ Ｑ',
    '微 信',
    '先交押金',
    '转 账',
    '分享 example.com',
    '加 v',
    '１３ ８-３４-５',
    'hi@domain',
    '二维码',
  ])
    expect(risky(text)).toBe(true)
  for (const text of ['C++、Qt 6.8', '周一 19:30 至 21:30', 'Vue.js、Rust'])
    expect(risky(text)).toBe(false)
})
it('失败重试复用提交键，成功后新建键，携带 CSRF', async () => {
  setActivePinia(createPinia())
  useAccount().profile = {
    csrf_token: 'a'.repeat(64),
    id: 'actor',
    nickname: '测试',
    avatar_consent: false,
    avatar_path: null,
    email_verified: true,
    role: 'member',
  }
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error('断网'))
    .mockImplementation(() => Response.json({ data: 'saved' }))
  vi.stubGlobal('fetch', request)
  const { save } = useTeamWrite()
  const send = () => save('/api/v1/teams', { title: '工具开发' }, 'POST', true)
  expect(await send()).toBeUndefined()
  expect(await send()).toBe('saved')
  expect(await send()).toBe('saved')
  const keys = request.mock.calls.map(([, opts]) => {
    expect(opts.headers['X-CSRF-Token']).toBe('a'.repeat(64))
    return opts.headers['Idempotency-Key']
  })
  expect(keys[0]).toBeTruthy()
  expect(keys[1]).toBe(keys[0])
  expect(keys[2]).not.toBe(keys[1])
})
it('区分满员和版本冲突', () => {
  expect(teamError(new ApiFailure(409, null, 'TEAM_FULL'))).toContain('名额已满')
  expect(teamError(new ApiFailure(409, null, 'STALE_VERSION'))).toContain('重新加载')
})
