import { test, expect } from '@playwright/test'

for (const width of [375, 768, 1440]) {
  test('同源开发代理和布局 ' + width, async ({ page }) => {
    await page.setViewportSize({ width, height: width === 375 ? 667 : 900 })
    const response = page.waitForResponse((r) => r.url().endsWith('/api/v1/version'))
    await page.goto('/')
    const result = await response
    expect(result.status()).toBe(200)
    const payload: unknown = await result.json()
    expect(payload).toMatchObject({ data: { version: expect.any(String) } })
    await expect(page.getByRole('status')).toContainText('前后端已连通')
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    await expect(page.getByRole('button', { name: '重新检查' })).toBeInViewport()
  })
}

test('代理中断后重新连接到真实后端', async ({ page }) => {
  await page.route('**/api/v1/version', (route) => route.abort(), { times: 1 })
  await page.goto('/')
  await expect(page.getByRole('status')).toContainText('暂时无法连接')
  await page.getByRole('button', { name: '重新检查' }).click()
  await expect(page.getByRole('status')).toContainText('前后端已连通')
})
