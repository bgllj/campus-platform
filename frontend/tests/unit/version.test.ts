import { afterEach, describe, expect, it, vi } from 'vitest'
import { fetchVersion } from '@/lib/version'

afterEach(() => vi.unstubAllGlobals())
describe('版本响应', () => {
  it('使用同源接口并读取版本', async () => {
    const request = vi.fn().mockResolvedValue(Response.json({ data: { version: '1.2.3' } }))
    vi.stubGlobal('fetch', request)
    await expect(fetchVersion()).resolves.toBe('1.2.3')
    expect(request).toHaveBeenCalledWith(
      '/api/v1/version',
      expect.objectContaining({ cache: 'no-store' }),
    )
  })
  it.each([null, {}, { data: null }, { data: { version: 42 } }, { data: { version: 'unknown' } }])(
    '拒绝无效结构 %j',
    async (body) => {
      vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json(body)))
      await expect(fetchVersion()).rejects.toThrow('Invalid version response')
    },
  )
  it('错误状态不能显示成功', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('', { status: 503 })))
    await expect(fetchVersion()).rejects.toThrow('API unavailable')
  })
})
