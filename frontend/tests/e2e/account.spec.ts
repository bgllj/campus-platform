import { test, expect, type Page, type APIRequestContext } from '@playwright/test'
import { randomInt } from 'node:crypto'

const password = 'Synthetic-Phrase-2026'
const updated = 'Updated-Phrase-2026'
async function received(request: APIRequestContext, email: string, subject: string) {
  const host = 'http://127.0.0.1:8025/api/v1'
  let code = ''
  await expect
    .poll(
      async () => {
        const response = await request.get(host + '/search', { params: { query: 'to:' + email } })
        const inbox = (await response.json()) as {
          messages: Array<{ ID: string; Subject: string }>
        }
        const match = inbox.messages.find((m) => m.Subject === '计算机协会 · ' + subject + '验证码')
        if (!match) return false
        const detail = (await (await request.get(host + '/message/' + match.ID)).json()) as {
          Text: string
        }
        code = detail.Text.match(/\d{6}/)?.[0] ?? ''
        return code.length === 6
      },
      { timeout: 12000 },
    )
    .toBe(true)
  return code
}
async function signIn(page: Page, email: string, pw: string) {
  await page.goto('/login')
  await page.locator('#email').fill(email)
  await page.locator('#password').fill(pw)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.getByText('邮箱已验证')).toBeVisible({ timeout: 15000 })
}
for (const width of [375, 768, 1440]) {
  test('账号页布局、邮箱提示和密码显示 ' + width, async ({ page }) => {
    await page.setViewportSize({ width, height: width === 375 ? 667 : 900 })
    await page.goto('/login')
    await expect(page).toHaveTitle(/计算机协会/)
    const button = page.getByRole('button', { name: '登录', exact: true })
    await expect(button).toBeInViewport()
    await page.locator('#email').fill('user@qq.com')
    await button.click()
    await expect(page.getByRole('alert')).toContainText('数字 QQ 邮箱')
    await page.getByRole('button', { name: '显示密码' }).click()
    await expect(page.locator('#password')).toHaveAttribute('type', 'text')
    await page.getByRole('link', { name: '注册账号' }).click()
    await expect(page.locator('#consent')).not.toBeChecked()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
  })
}
test('匿名访问资料时返回登录，跨源请求被拒绝', async ({ page }) => {
  await page.goto('/me')
  await expect(page).toHaveURL(/\/login\?next=/)
  const res = await page.request.post('/api/v1/auth/login', {
    headers: { Origin: 'https://unauthorized.example' },
    data: {},
  })
  expect(res.status()).toBe(403)
})
test('通过本地 SMTP 注册、登录、编辑、找回密码并撤销旧会话', async ({ page, request, browser }) => {
  test.setTimeout(135000)
  const email = '999999999999' + randomInt(100000, 999999) + '@qq.com'
  await page.goto('/register')
  await page.locator('#email').fill(email)
  const sentAt = Date.now()
  await page.getByRole('button', { name: '发送验证码' }).click()
  await expect(page.getByRole('status')).toContainText('已受理')
  await expect(page.getByRole('button', { name: /秒后重发/ })).toBeDisabled()
  await page.locator('#code').fill(await received(request, email, '注册'))
  await page.locator('#nickname').fill('小林')
  await page.locator('#password').fill(password)
  await page.getByRole('button', { name: '注册账号' }).click()
  await expect(page.getByRole('status')).toContainText('注册成功', { timeout: 15000 })
  await page.goto('/notifications')
  await expect(page).toHaveURL(/\/login\?next=/)
  await page.locator('#email').fill(email)
  await page.locator('#password').fill(password)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.getByRole('heading', { name: '通知' })).toBeVisible({ timeout: 15000 })
  await page.getByRole('link', { name: '队伍群聊' }).click()
  await expect(page.getByRole('heading', { name: '队伍群聊' })).toBeVisible()
  await page.getByRole('link', { name: '个人资料' }).click()
  await expect(page.getByText('邮箱已验证')).toBeVisible()
  await expect(page.locator('body')).not.toContainText(email)
  expect(await page.evaluate(() => document.cookie)).not.toContain('ca_session')
  await page.setViewportSize({ width: 375, height: 667 })
  await page.locator('#nickname').fill('超长昵称'.repeat(6))
  await page.getByRole('button', { name: '保存修改' }).click()
  await expect(page.getByText('个人资料已保存。')).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
  await page.locator('#nickname').fill('林同学')
  await page.locator('#consent').check()
  await page.getByRole('button', { name: '保存修改' }).click()
  await expect(page.getByText('个人资料已保存。')).toBeVisible()
  await page.reload()
  await expect(page.locator('#nickname')).toHaveValue('林同学')
  await expect(page.locator('#consent')).toBeChecked()
  await page.locator('#consent').uncheck()
  await page.getByRole('button', { name: '保存修改' }).click()
  await expect(page.getByText('个人资料已保存。')).toBeVisible()
  const secondSession = await browser.newContext()
  const other = await secondSession.newPage()
  try {
    await other.goto('/reset')
    await other.locator('#email').fill(email)
    // Verify the real 60-second cross-purpose delivery cooldown, without bypassing the server clock.
    const early = await other.request.post('/api/v1/auth/codes', {
      headers: { Origin: 'http://127.0.0.1:5173' },
      data: { email, purpose: 'reset' },
    })
    expect(early.status()).toBe(429)
    await new Promise((resolve) => setTimeout(resolve, Math.max(0, sentAt + 62000 - Date.now())))
    await other.getByRole('button', { name: '发送验证码' }).click()
    await expect(other.getByRole('status')).toContainText('已受理')
    await other.locator('#code').fill(await received(request, email, '重置密码'))
    await other.locator('#password').fill(updated)
    await other.getByRole('button', { name: '重置密码' }).click()
    await expect(other.getByRole('status')).toContainText('密码已重置', { timeout: 15000 })
    expect((await page.request.get('/api/v1/me')).status()).toBe(401)
    await signIn(other, email, updated)
    const tab = await other.context().newPage()
    await tab.goto('/me')
    await expect(tab.getByText('邮箱已验证')).toBeVisible()
    await other.getByRole('button', { name: '退出登录' }).click()
    await tab.bringToFront()
    await expect(tab).toHaveURL(/\/login\?next=/)
    await expect(tab.locator('#nickname')).toHaveCount(0)
    await tab.close()
    await expect(other.getByRole('heading', { name: '欢迎回来' })).toBeVisible()
    expect((await other.request.get('/api/v1/me')).status()).toBe(401)
  } finally {
    await secondSession.close()
  }
})
