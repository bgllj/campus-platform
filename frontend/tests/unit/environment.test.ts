import { createApp } from 'vue'
import { expect, it, vi } from 'vitest'
import EnvironmentCheck from '@/pages/EnvironmentCheck.vue'

it('连接失败可以重试，等待时禁用重复操作', async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error('Network'))
    .mockResolvedValueOnce(Response.json({ data: { version: '1.0.1' } }))
  vi.stubGlobal('fetch', request)
  const app = createApp(EnvironmentCheck)
  const root = document.createElement('div')
  try {
    app.mount(root)
    await vi.waitFor(() => expect(root.textContent).toContain('暂时无法连接'))
    const button = root.querySelector('button')
    expect(button?.disabled).toBe(false)
    button?.click()
    button?.click()
    await vi.waitFor(() => expect(root.textContent).toContain('v1.0.1'))
    expect(request).toHaveBeenCalledTimes(2)
  } finally {
    app.unmount()
    vi.unstubAllGlobals()
  }
})
