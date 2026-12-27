import { createApp } from 'vue'
import { expect, it, vi } from 'vitest'
import EnvironmentCheck from '@/pages/EnvironmentCheck.vue'

it('接口和就绪探针独立报告，失败可重试，双击不重复请求', async () => {
  const id = '00000000-0000-4000-8000-000000000001'
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error('Network'))
    .mockResolvedValueOnce(Response.json({ data: { status: 'ok' } }))
    .mockResolvedValueOnce(Response.json({ data: { version: '1.0.1' } }))
    .mockResolvedValueOnce(
      new Response('sensitive', { status: 503, headers: { 'X-Request-ID': id } }),
    )
    .mockResolvedValueOnce(Response.json({ data: { version: '1.0.1' } }))
    .mockResolvedValueOnce(Response.json({ data: { status: 'ok' } }))
  vi.stubGlobal('fetch', request)
  const app = createApp(EnvironmentCheck)
  const root = document.createElement('div')
  try {
    app.mount(root)
    expect(root.textContent).toContain('正在检查')
    expect(root.textContent).not.toContain('暂时无法连接')
    await vi.waitFor(() => expect(root.textContent).toContain('暂时无法连接'))
    expect(root.textContent).toContain('数据库已就绪')
    const button = root.querySelector('button')
    expect(button?.disabled).toBe(false)
    button?.click()
    button?.click()
    await vi.waitFor(() => expect(root.textContent).toContain('v1.0.1'))
    expect(request).toHaveBeenCalledTimes(4)
    expect(root.textContent).toContain('未确认数据库就绪')
    expect(root.textContent).toContain(id)
    expect(root.textContent).not.toContain('sensitive')
    button?.click()
    await vi.waitFor(() => expect(root.textContent).toContain('数据库已就绪'))
    expect(root.textContent).not.toContain(id)
  } finally {
    app.unmount()
    vi.unstubAllGlobals()
  }
})
