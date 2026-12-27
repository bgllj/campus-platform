import { afterEach, expect, it, vi } from 'vitest'
import { checkReadiness } from '@/lib/health'
import { ApiFailure } from '@/lib/api'

afterEach(() => vi.unstubAllGlobals())
it('就绪接口必须明确返回 ok', async () => {
  const request = vi.fn().mockResolvedValue(Response.json({ data: { status: 'unknown' } }))
  vi.stubGlobal('fetch', request)
  await expect(checkReadiness()).rejects.toThrow('Invalid readiness response')
  expect(request).toHaveBeenCalledWith(
    '/api/v1/health/ready',
    expect.objectContaining({ cache: 'no-store' }),
  )
})
it('不把未经验证的响应头作为请求编号展示', () => {
  expect(new ApiFailure(503, 'sensitive').requestId).toBeUndefined()
})
