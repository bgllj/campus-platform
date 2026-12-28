import { test, expect } from '@playwright/test'

for (const width of [375, 1280]) {
  test(`图标、活动定位和探索入口适配 ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: width === 375 ? 812 : 720 })
    await page.goto('/')
    const nav = page.getByRole('navigation', { name: '主导航' })
    for (const name of ['首页', '找队友', '找工具']) {
      const link = nav.getByRole('link', { name, exact: true })
      await expect(link.locator('svg[aria-hidden="true"]')).toBeVisible()
    }
    await expect(page.locator('.flow[aria-hidden="true"] svg')).toBeVisible()
    const graphics = page.locator('.brand img, .destination img')
    await expect(graphics).toHaveCount(3)
    for (const image of await graphics.all()) {
      await expect(image).toHaveAttribute('alt', '')
      await image.evaluate((el) => (el as HTMLImageElement).decode())
    }
    const events = page.locator('#activities')
    const explore = page.getByRole('region', { name: '探索入口' })
    if (width >= 1024) {
      const feed = (await events.boundingBox())!
      const directory = (await explore.boundingBox())!
      expect(directory.x).toBeGreaterThan(feed.x + feed.width)
      expect(directory.y).toBeCloseTo(feed.y)
      await expect(explore.getByRole('link').last()).toBeInViewport({ ratio: 1 })
    } else {
      await expect(page.locator('.explore')).toBeHidden()
      await page.getByRole('button', { name: '加入协会' }).click()
      await expect(page.locator('#join')).toBeFocused()
      await expect(page.getByRole('button', { name: '入会指南' })).toHaveAttribute(
        'aria-pressed',
        'true',
      )
    }
    const browse = page.getByRole('link', { name: '浏览活动' })
    await browse.focus()
    await page.keyboard.press('Enter')
    if (width >= 1024) {
      await expect(events).toBeFocused()
      await expect(page.locator('#events-title')).toBeInViewport()
      await explore.getByRole('link', { name: /找工具/ }).click()
    } else {
      const first = events.locator('[data-slide]').first()
      await expect(first).toBeFocused()
      await expect(first).toBeInViewport()
      await nav.getByRole('link', { name: '找工具' }).click()
    }
    await expect(nav.getByRole('link', { name: '找工具' })).toHaveAttribute('aria-current', 'page')
  })
}
