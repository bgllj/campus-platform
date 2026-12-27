import { beforeEach, afterEach, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useAccount, returnPath } from '@/lib/account'
import { readData, ApiFailure, explain } from '@/lib/api'
beforeEach(() => {
  setActivePinia(createPinia())
})
afterEach(() => {
  vi.unstubAllGlobals()
})
const data = {
  id: 'test',
  nickname: '同学',
  avatar_consent: false,
  email_verified: true,
  csrf_token: 'a'.repeat(64),
  role: 'member',
}

it('只接受已开放的精确回跳路径，拒绝嵌套地址和异常查询', () => {
  for (const path of ['/', '/tools', '/teams', '/me', '/notifications', '/messages', '/dev'])
    expect(returnPath(path)).toBe(path)
  for (const path of [
    '/teams?next=//test',
    '/tools#bad',
    '/\\host',
    '/%2fhost',
    '/register',
    '/reset',
    '/api/v1/version',
    '/tools/27',
  ])
    expect(returnPath(path)).toBe('/me')
})
it('登录态区分匿名、禁止访问、网络错误和认证成功', async () => {
  const request = vi
    .fn()
    .mockResolvedValueOnce(new Response('', { status: 401 }))
    .mockResolvedValueOnce(new Response('', { status: 403 }))
    .mockRejectedValueOnce(new Error('private'))
    .mockResolvedValueOnce(Response.json({ data }))
  vi.stubGlobal('fetch', request)
  const user = useAccount()
  for (const state of ['ready', 'denied', 'unavailable', 'ready']) {
    const pending = user.restore()
    expect(user.state).toBe('pending')
    await pending
    expect(user.state).toBe(state)
    expect(user.errorMessage).not.toContain('private')
  }
  expect(user.profile?.nickname).toBe('同学')
})
it('退出后迟到的请求不能重新填入个人资料', async () => {
  let finish!: (value: Response) => void
  const response = new Promise<Response>((resolve) => (finish = resolve))
  vi.stubGlobal('fetch', vi.fn().mockReturnValue(response))
  const user = useAccount()
  const pending = user.restore()
  user.clear()
  finish(Response.json({ data }))
  expect(await pending).toBe(false)
  expect(user.profile).toBeNull()
})
it('没有会话不提交资料，身份不匹配不覆盖昵称', async () => {
  const request = vi
    .fn()
    .mockResolvedValueOnce(Response.json({ data }))
    .mockResolvedValueOnce(Response.json({ data: { ...data, id: 'other', nickname: '其他人' } }))
  vi.stubGlobal('fetch', request)
  const user = useAccount()
  await expect(user.save('新昵称', false)).rejects.toMatchObject({ status: 401 })
  expect(request).not.toHaveBeenCalled()
  await user.restore()
  await expect(user.save('新昵称', false)).rejects.toMatchObject({ status: 409 })
  expect(user.profile?.nickname).toBe('同学')
  expect(request).toHaveBeenLastCalledWith(
    '/api/v1/me',
    expect.objectContaining({
      redirect: 'error',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': data.csrf_token },
    }),
  )
})
it('请求取消传给 fetch，取消与网络错误可以区分', async () => {
  const c = new AbortController()
  vi.stubGlobal(
    'fetch',
    vi.fn(
      (_url: string, options: RequestInit) =>
        new Promise((_, reject) =>
          options.signal?.addEventListener('abort', () => reject(options.signal?.reason)),
        ),
    ),
  )
  const pending = readData('/api/v1/version', { signal: c.signal })
  c.abort()
  await expect(pending).rejects.toMatchObject({ name: 'AbortError' })
})
it('禁止路径穿越，非 JSON 异常不泄露返回正文', async () => {
  const request = vi.fn().mockResolvedValueOnce(new Response('internal address'))
  vi.stubGlobal('fetch', request)
  await expect(readData('/api/v1/../secrets')).rejects.toMatchObject({ status: 400 })
  expect(request).not.toHaveBeenCalled()
  await expect(readData('/api/v1/version')).rejects.toMatchObject({ status: 502 })
  expect(explain(new ApiFailure(409))).toContain('已更新')
  expect(explain(new DOMException('private', 'TimeoutError'))).toContain('超时')
})
it('区分有数据和无响应体的创建结果', async () => {
  vi.stubGlobal(
    'fetch',
    vi
      .fn()
      .mockResolvedValueOnce(Response.json({ data: { id: 'one' } }, { status: 201 }))
      .mockResolvedValueOnce(new Response(null, { status: 201 })),
  )
  expect(await readData('/api/v1/example', { method: 'POST', body: {} })).toEqual({ id: 'one' })
  expect(await readData('/api/v1/example', { method: 'POST', body: {} })).toBeUndefined()
})
