import { test, expect, type Page } from '@playwright/test'
import { AxeBuilder } from '@axe-core/playwright'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { randomInt } from 'node:crypto'
import { received } from './mail'
const password = 'Synthetic-Meeting-2026'
async function register(page: Page, nickname: string) {
  const email = '999999999998' + randomInt(100000, 999999) + '@qq.com'
  const headers = { Origin: 'http://127.0.0.1:5173' }
  const sent = await page.request.post('/api/v1/auth/codes', {
    headers,
    data: { email, purpose: 'register' },
  })
  expect(sent.ok()).toBeTruthy()
  const code = await received(page.request, email, '注册')
  const res = await page.request.post('/api/v1/auth/register', {
    headers,
    data: { email, password, code, nickname, avatar_consent: false },
  })
  expect(res.ok()).toBeTruthy()
  return email
}
async function login(page: Page, email: string) {
  await page.locator('#email').fill(email)
  await page.locator('#password').fill(password)
  await page.getByRole('button', { name: '登录', exact: true }).click()
}
async function audit(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth === innerWidth)).toBe(true)
  const a = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze()
  expect(a.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])).toEqual([])
}
test('管理员发起报名，分享后登录回跳、提交、回执、权限与 CSV', async ({ page, browser }) => {
  test.setTimeout(120000)
  const db = new URL(process.env.DATABASE_URL ?? '').pathname.slice(1)
  if (!/^ca_browser_[a-f0-9]{32}$/.test(db)) throw Error('Requires isolated browser database')
  const admin = await register(page, '活动测试员')
  execFileSync('docker', [
    'compose',
    'exec',
    '-T',
    'db',
    'psql',
    '-U',
    'campus',
    '-d',
    db,
    '-v',
    'ON_ERROR_STOP=1',
    '-c',
    "UPDATE users SET role='admin' WHERE nickname='活动测试员'",
  ])
  await page.goto('/login')
  await login(page, admin)
  await page.getByRole('link', { name: '协会管理' }).click()
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('协会资料').click()
  await page.getByLabel('协会简介').fill('一起做项目')
  await button('保存资料').click()
  await expect(page.getByText('已更新首页资料。')).toBeVisible()
  await button('活动管理').click()
  await button('新建活动').click()
  await page.setViewportSize({ width: 375, height: 812 })
  await page.getByLabel('活动名称').fill('开发分享会')
  const date = (days: number) =>
    new Date(Date.now() + days * 86400000).toISOString().slice(0, 10) + 'T10:00'
  await page.getByLabel('开始时间').fill(date(2))
  await page.getByLabel('结束时间').fill(date(3))
  await page.getByLabel('报名开始').fill(date(-1))
  await page.getByLabel('报名截止').fill(date(1))
  await page.getByLabel('活动地点').fill('教室')
  await page.getByLabel('参加条件').fill('对编程感兴趣')
  await page.getByLabel('活动介绍').fill('一起体验项目开发。')
  await page.getByLabel('组队关键词').fill('Web')
  await page.getByLabel('题目', { exact: true }).fill('最想解决的问题')
  for (const [kind, title, options] of [
    ['single', '经验', '刚入门\n有经验'],
    ['multiple', '方向', '前端\n后端'],
  ] as const) {
    await button('添加题目').click()
    const group = page.locator('fieldset').last()
    await group.getByLabel('题目', { exact: true }).fill(title)
    await group.getByLabel('题型').selectOption(kind)
    await group.getByLabel(/选项/).fill(options)
  }
  await page.getByLabel('公开发布').check()
  await audit(page)
  await button('保存并发布').click()
  const share = button('分享填写链接')
  await share.click()
  const link = await page.getByLabel('活动分享地址').inputValue()
  expect(link).toMatch(/^http:\/\/127\.0\.0\.1:5173\/activities\/[a-f0-9-]{36}$/)
  await audit(page)
  await page.keyboard.press('Escape')
  await expect(share).toBeFocused()
  const context = await browser.newContext({ viewport: { width: 375, height: 812 } })
  const member = await context.newPage()
  const email = await register(member, '测试同学')
  await member.goto('/')
  await expect(member.getByText(/一起做项目/)).toBeVisible()
  await member.getByText('找备赛伙伴').click()
  await expect(member.getByText('备赛关键词 · Web')).toBeVisible()
  await member.getByText('清空关键词').click()
  await expect(member).toHaveURL(/\/teams$/)
  await member.goto(link)
  await member.getByText('登录后填写').click()
  await login(member, email)
  await expect(member).toHaveURL(link)
  const submit = member.getByRole('button', { name: '提交报名' })
  await submit.click()
  await expect(member.getByLabel('最想解决的问题')).toBeFocused()
  await member.getByLabel('最想解决的问题').fill('=1+2,测试')
  await member.getByLabel('刚入门').check()
  await member.getByLabel('前端').check()
  await member.getByLabel('后端').check()
  await member.getByLabel(/我同意/).check()
  await audit(member)
  await submit.click()
  await expect(member.getByText(/已成功报名/)).toBeVisible()
  await member.reload()
  await expect(member.getByText(/已成功报名/)).toBeVisible()
  await expect(submit).toHaveCount(0)
  await member.goto('/admin/club')
  await expect(member.getByText('没有访问权限')).toBeVisible()
  await context.close()
  await button('刷新活动').click()
  await expect(page.getByText(/已报名 1 人/)).toBeVisible()
  const ready = page.waitForEvent('download')
  await button('导出 CSV').click()
  const csv = await readFile(await (await ready).path(), 'utf8')
  expect(csv).toContain('提交时间（北京时间）')
  expect(csv).toContain('测试同学')
  expect(csv).toContain("'=1+2,测试")
  expect(csv).toContain('前端、后端')
  expect(csv).not.toContain('@qq.com')
  await button('编辑').click()
  await expect(page.getByLabel('报名方式')).toBeDisabled()
  await expect(page.getByLabel('结束时间')).toBeDisabled()
  await page.getByLabel('公开发布').uncheck()
  await button('保存草稿').click()
  await expect(page.getByText('已保存草稿。')).toBeVisible()
  await page.goto(link)
  await expect(page.getByText('内容不存在或已下架。')).toBeVisible()
})

test('首页分区独立重试，外链按服务端时间自动收起', async ({ page }) => {
  let retry = false
  await page.route('**/api/v1/activities', async (route) => {
    if (!retry) return route.fulfill({ status: 503 })
    return route.continue()
  })
  await page.goto('/')
  await expect(page.getByText('活动暂时加载失败')).toBeVisible()
  await expect(page.locator('#join')).toContainText('网站账号')
  retry = true
  await page.getByRole('button', { name: '重新加载' }).click()
  await expect(page.getByText('近期活动筹备中')).toBeVisible()
  const id = '032295af-2403-4b5d-8dea-084f608ba535'
  let open = true
  await page.route('**/api/v1/activities/' + id, async (route) => {
    await route.fulfill({
      json: {
        data: {
          id,
          state: open ? 'open' : 'closed',
          server_time: open ? '2027-03-03T00:00:00Z' : '2027-03-03T00:00:02Z',
          activity: {
            title: '外部报名测试',
            version: 1,
            place: '教室',
            description: '交流',
            eligibility: '全校',
            starts_at: '2027-03-04T00:00:00Z',
            ends_at: '2027-03-04T02:00:00Z',
            mode: 'external',
            signup_start: '2027-03-02T00:00:00Z',
            signup_end: '2027-03-03T00:00:02Z',
            signup_url: open ? 'https://docs.qq.com/form/page/example' : '',
            questions: [],
            team_keyword: '',
            published: true,
            recap: '',
          },
        },
      },
    })
    open = false
  })
  await page.goto('/activities/' + id)
  const external = page.getByRole('link', { name: '前往外部报名' })
  await expect(external).toHaveAttribute('href', 'https://docs.qq.com/form/page/example')
  await expect(external).toHaveAttribute('rel', 'noopener noreferrer')
  await expect(external).toHaveCount(0)
  await expect(page.getByText('报名已结束').first()).toBeVisible()
})
