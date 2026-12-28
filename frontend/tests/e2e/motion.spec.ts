import { test, expect } from '@playwright/test'

test('桌面鼠标在首屏轻移曲线，移至卡片或离开页面后复位', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.goto('/')
  const art = page.locator('.intro')
  const ribbon = art.locator('.ribbon')
  await expect(ribbon).toBeVisible()
  await expect(ribbon.locator('ellipse').first()).toBeAttached()
  await page.mouse.move(1160, 236)
  await expect(art).toHaveAttribute('data-lit', '')
  await expect(art).toHaveCSS('cursor', /url\(/)
  await expect
    .poll(() =>
      art.evaluate((e) => parseFloat((e as HTMLElement).style.getPropertyValue('--offset-x'))),
    )
    .toBeGreaterThan(0)
  await expect
    .poll(() =>
      art.evaluate((e) => parseFloat((e as HTMLElement).style.getPropertyValue('--tilt'))),
    )
    .toBeGreaterThan(0)
  await page.mouse.move(310, 300, { steps: 6 })
  await expect
    .poll(() =>
      art.evaluate((e) => parseFloat((e as HTMLElement).style.getPropertyValue('--offset-x'))),
    )
    .toBeLessThan(0)
  await expect(art.locator('.flow')).toHaveCSS('pointer-events', 'none')
  const card = page.locator('.destination').first()
  await card.hover()
  await expect(card).toHaveAttribute('data-lit', '')
  await expect(art).not.toHaveAttribute('data-lit')
  await card.click()
  await expect(page).toHaveURL(/\/teams$/)
  await expect(page.locator('[data-lit]')).toHaveCount(0)
})

test('开启减少动态效果后即时复位，原生输入及键盘焦点不受影响', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.goto('/login')
  const poster = page.locator('.poster')
  await expect(poster).toBeVisible()
  await page.mouse.move(222, 267)
  await expect(poster).toHaveAttribute('data-lit', '')
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expect(poster).not.toHaveAttribute('data-lit')
  await expect(poster.locator('.ribbon')).toHaveCSS('transform', 'none')
  await page.mouse.move(320, 410)
  await expect(poster).not.toHaveAttribute('data-lit')
  await expect(poster).not.toHaveCSS('cursor', /url\(/)
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.mouse.move(430, 245)
  await expect(poster).toHaveAttribute('data-lit', '')
  const email = page.locator('#email')
  await email.click()
  await expect(email).toBeFocused()
  await expect(email).toHaveCSS('cursor', 'text')
  await expect(poster).not.toHaveAttribute('data-lit')
})

test.describe('触控设备', () => {
  test.use({ hasTouch: true, viewport: { width: 1024, height: 800 } })
  test('平板保持静态背景且可轻触入会入口', async ({ page }) => {
    await page.goto('/')
    const art = page.locator('.intro')
    await expect(art).toBeVisible()
    await page.mouse.move(846, 222)
    await expect(art).not.toHaveAttribute('data-lit')
    await expect(art.locator('.ribbon')).toHaveCSS('transform', 'none')
    await expect(art).not.toHaveCSS('cursor', /url\(/)
    await page.getByRole('button', { name: '加入协会' }).tap()
    await expect(page.locator('#join')).toBeFocused()
  })
})
