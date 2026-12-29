import { test, expect, type Page } from '@playwright/test'
import { AxeBuilder } from '@axe-core/playwright'

const noOverlap = async (page: Page) => {
  expect(await page.evaluate(() => document.documentElement.scrollWidth === innerWidth)).toBe(true)
  const links = page.getByRole('navigation').getByRole('link')
  for (const link of await links.all()) {
    await expect(link).toBeInViewport()
    const box = await link.boundingBox()
    expect(box?.height).toBeGreaterThanOrEqual(44)
    expect(box?.width).toBeGreaterThanOrEqual(44)
  }
}

for (const width of [320, 375, 390, 640, 768, 1024, 1440]) {
  test('公开入口与导航适配 ' + width, async ({ page }) => {
    await page.setViewportSize({ width, height: width < 640 ? 667 : 900 })
    await page.goto('/')
    await expect(page.getByRole('heading', { name: '计算机协会' })).toBeInViewport()
    await expect(page.getByRole('button', { name: '加入协会' })).toBeInViewport()
    const nav = page.getByRole('navigation', { name: '主导航' })
    await expect(nav.getByRole('link')).toHaveText(['首页', '找队友', '找工具'])
    await expect(page.getByRole('link', { name: '登录', exact: true })).toBeVisible()
    await noOverlap(page)
    if (width < 640) {
      const footer = page.getByRole('link', { name: '服务状态' })
      await footer.scrollIntoViewIfNeeded()
      await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
      const bar = await nav.boundingBox()
      const link = await footer.boundingBox()
      expect(link!.y + link!.height).toBeLessThanOrEqual(bar!.y)
    }
    await nav.getByText('找队友').click()
    await expect(page).toHaveURL(/\/teams$/)
    await expect(nav.getByText('找队友')).toHaveAttribute('aria-current', 'page')
    await expect(page.getByRole('main')).toBeFocused()
    await expect(page.getByRole('heading', { name: '找队友', exact: true })).toBeVisible()
    await nav.getByText('找工具').click()
    await expect(page.getByRole('heading', { name: '找工具' })).toBeVisible()
    await page.reload()
    await expect(page.getByRole('searchbox', { name: '搜索工具' })).toBeVisible()
    const search = page.getByRole('button', { name: '搜索', exact: true })
    await expect(search).toBeInViewport()
    expect(
      await search.evaluate((node) => {
        const text = document.createRange()
        text.selectNodeContents(node)
        return text.getClientRects().length
      }),
    ).toBe(1)
    await noOverlap(page)
    await nav.getByText('首页', { exact: true }).click()
    await expect(page.getByRole('heading', { name: '计算机协会' })).toBeVisible()
  })
}

test('键盘跳转、入会说明焦点与减弱动效', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  const join = page.getByRole('button', { name: '加入协会' })
  await expect(join).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(page.getByText('跳到主要内容')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('main')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(join).toBeFocused()
  expect(await join.evaluate((el) => getComputedStyle(el).transitionDuration)).toBe('0s')
  await page.keyboard.press('Enter')
  await expect(page.locator('#join')).toBeFocused()
  await expect(page.locator('#join')).toBeInViewport()
})

test('匿名深链接经注册、找回路径保留站内回跳，未知地址可恢复', async ({ page }) => {
  await page.goto('/messages')
  await expect(page.locator('#email')).toBeVisible()
  const next = () => new URL(page.url()).searchParams.get('next')
  expect(next()).toBe('/messages')
  for (const label of ['注册账号', '返回登录', '忘记密码？', '返回登录']) {
    await page.getByRole('link', { name: label }).click()
    expect(next()).toBe('/messages')
  }
  await page.goto('/does-not-exist')
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible()
  await page.getByText('返回首页').click()
  await expect(page.getByRole('button', { name: '加入协会' })).toBeVisible()
})

test('会话请求失败不阻断公开页，单独重试后恢复', async ({ page }) => {
  await page.route('**/api/v1/me', (r) => r.abort(), { times: 1 })
  await page.goto('/')
  await expect(page.getByRole('button', { name: '重试登录状态' })).toBeVisible()
  await page.getByRole('navigation').getByText('找工具').click()
  await expect(page.getByRole('searchbox', { name: '搜索工具' })).toBeVisible()
  await page.getByRole('button', { name: '重试登录状态' }).click()
  await expect(page.getByRole('link', { name: '登录', exact: true })).toBeVisible()
  await expect(page).toHaveURL(/\/tools$/)
})

test('受保护入口区分加载、网络异常、拒绝访问和匿名', async ({ page }) => {
  let release!: () => void
  const gate = new Promise<void>((r) => (release = r))
  await page.route(
    '**/api/v1/me',
    async (route) => {
      await gate
      await route.abort()
    },
    { times: 1 },
  )
  await page.goto('/me')
  await expect(page.getByText('正在确认登录状态', { exact: true })).toBeVisible()
  await expect(page.locator('#nickname')).toHaveCount(0)
  release()
  await expect(page.getByRole('alert')).toContainText('暂时无法确认登录状态')
  await page.route('**/api/v1/me', (r) => r.fulfill({ status: 403, body: 'private error' }), {
    times: 1,
  })
  await page.getByText('重新加载').click()
  await expect(page.getByRole('alert')).toContainText('没有访问权限')
  await expect(page.locator('body')).not.toContainText('private error')
  await page.getByText('重新加载').click()
  await expect(page).toHaveURL(/\/login\?next=/)
})

test('表单错误与输入框关联并移动焦点', async ({ page }) => {
  await page.goto('/login')
  await page.getByRole('button', { name: '登录', exact: true }).click()
  const email = page.getByLabel('QQ 邮箱')
  await expect(email).toBeFocused()
  await expect(email).toHaveAccessibleDescription(/请输入数字 QQ 邮箱/)
  await email.fill('123456@qq.com')
  await expect(email).toHaveAttribute('aria-invalid', 'false')
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.locator('#password')).toBeFocused()
  await expect(page.locator('#password')).toHaveAccessibleDescription(/密码长度/)
})
test('公开布局、入会说明和账号表单通过 axe WCAG AA 自动规则', async ({ page }) => {
  test.setTimeout(120000)
  for (const path of ['/', 'join', '/login', '/register', '/reset', '/teams', '/dev']) {
    if (path === 'join') await page.getByRole('button', { name: '加入协会' }).click()
    else {
      await page.goto(path)
      await expect(page.locator('h1')).toBeVisible()
    }
    if (path === '/dev') await expect(page.getByText('数据库已就绪')).toBeVisible()
    const result = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze()
    expect(
      result.violations.map((v) => [v.id, v.nodes.map((n) => n.target)]),
      path,
    ).toEqual([])
  }
})
