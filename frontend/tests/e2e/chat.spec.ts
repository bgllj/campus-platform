import { test, expect, type Page } from '@playwright/test'
import { member, moderator, audit } from './accounts'
test('双端群聊、断线补读、受限引用、公告、举报、禁言与多端撤权', async ({ page, browser }) => {
  test.setTimeout(180000)
  const phone = await browser.newContext({
    viewport: { width: 375, height: 812 },
    isMobile: true,
    hasTouch: true,
  })
  const b = await phone.newPage()
  const errors: string[] = []
  for (const p of [page, b]) {
    p.setDefaultTimeout(9500)
    p.on('pageerror', (e) => errors.push(e.message))
    p.on('dialog', (d) => d.accept())
  }
  await b.addInitScript(() => {
    const Native = window.WebSocket
    window.WebSocket = class extends Native {
      constructor(url: string | URL, protocols?: string | string[]) {
        super(url, protocols)
        if (url.toString().endsWith('/api/v1/ws'))
          window.addEventListener('simulate-disconnect', () => this.close(), { once: true })
      }
    }
  })
  const captain = await member(page, '海报队长')
  const applicant = await member(b, '海报同学')
  const title = '社团海报小组'
  const id = await captain('/teams', {
    title,
    category: 'project',
    capacity: 3,
    skills: '排版',
    tasks: '设计活动海报',
    schedule: '周六',
    deadline: new Date(Date.now() + 86400000).toISOString(),
  })
  const open = async (p: Page) => {
    await p.goto('/messages')
    await p.getByRole('link', { name: new RegExp(title) }).click()
    await expect(p.getByText(/实时连接/)).toBeVisible()
  }
  const btn = (p: Page, name: string) => p.getByRole('button', { name, exact: true })
  const type = async (p: Page, body: string) => {
    const input = p.getByLabel('群消息', { exact: true })
    await input.fill(body)
    await btn(p, '发送').click()
    await expect(p.locator('.bubble p').filter({ hasText: body })).toHaveCount(1)
  }
  await open(page)
  await type(page, '入队前的讨论')
  const app = await applicant('/teams/' + id + '/applications', {
    intro: '视觉设计',
    skills: '字体',
    reason: '想一起练习',
  })
  await captain('/applications/' + app + '/decision', { decision: 'approve', version: 1 })
  await type(page, '周六下午一起排版')
  await expect(b.getByTestId('unread')).toHaveText('1')
  await open(b)
  await expect(b.locator('.bubble p')).toHaveText(['周六下午一起排版'])
  await expect(b.getByTestId('unread')).toHaveCount(0)
  await expect(b.getByLabel('群消息', { exact: true })).toBeInViewport({ ratio: 1 })
  await b.getByLabel('群消息', { exact: true }).fill('先交押金')
  await expect(btn(b, '发送')).toBeDisabled()
  await b.getByLabel('群消息', { exact: true }).clear()
  await btn(b, '引用第 2 条消息').click()
  await type(b, '我负责图标')
  await expect(page.locator('blockquote')).toContainText('周六下午一起排版')
  await audit(b)
  await btn(page, '群公告').click()
  await page.getByLabel('公告内容').fill('请带好手稿')
  await btn(page, '保存公告').click()
  await expect(b.getByText('请带好手稿')).toBeVisible()
  await btn(b, '举报第 2 条消息').click()
  await btn(b, '提交举报').click()
  await expect(b.getByText(/举报已收到/)).toBeVisible()
  await btn(b, '关闭').click()
  await b.evaluate(() => window.dispatchEvent(new Event('simulate-disconnect')))
  await expect(b.locator('.meta').filter({ hasText: /正在重连/ })).toBeVisible()
  await type(page, '刚刚更新了海报')
  await expect(b.locator('.bubble p').last()).toHaveText('刚刚更新了海报', { timeout: 15000 })
  await expect(b.locator('.bubble')).toHaveCount(3)
  await btn(page, '查看队伍成员').click()
  await btn(page, '禁言').click()
  await expect(b.getByText(/已禁言至/)).toBeVisible()
  await btn(page, '解除禁言').click()
  await expect(b.getByLabel('群消息', { exact: true })).toBeVisible()
  const tab = await phone.newPage()
  await tab.goto(b.url())
  await expect(tab.getByText('刚刚更新了海报')).toBeVisible()
  await btn(page, '移出队伍').click()
  for (const p of [b, tab]) {
    await expect(p).toHaveURL(/\/messages$/)
    await expect(p.getByText(/访问权限已收回|成员身份已变更/)).toBeVisible()
    await expect(p.locator('.bubble')).toHaveCount(0)
    await expect(p.getByLabel('群消息', { exact: true })).toHaveCount(0)
  }
  await b.goto('/me/reports')
  await expect(b.getByRole('heading', { name: '群消息举报' })).toBeVisible()
  await expect(b.getByText('周六下午一起排版')).toHaveCount(0)
  const staff = await browser.newContext()
  const admin = await staff.newPage()
  admin.on('dialog', (d) => d.accept())
  await moderator(admin, '消息核验员')
  await admin
    .getByRole('article')
    .filter({ hasText: '群消息举报' })
    .getByRole('button', { name: '领取案件' })
    .first()
    .click()
  await expect(admin.getByText('周六下午一起排版')).toHaveCount(0)
  await expect(btn(admin, '查看单条证据')).toBeDisabled()
  await admin.getByLabel('查阅用途').selectOption('verify')
  await btn(admin, '查看单条证据').click()
  await expect(admin.getByText('周六下午一起排版')).toBeVisible()
  await expect(admin.getByText('入队前的讨论')).toHaveCount(0)
  await btn(admin, '收起证据').click()
  await expect(admin.getByText('周六下午一起排版')).toHaveCount(0)
  await admin.getByLabel('处理理由').fill('经核验隐藏该条内容')
  await btn(admin, '下架并结案').click()
  await expect(admin.getByText(/处理结果已保存/)).toBeVisible()
  await expect(page.getByText('消息已隐藏')).toBeVisible()
  await expect(page.getByText('引用消息已不可用')).toBeVisible()
  await expect(page.getByText('周六下午一起排版')).toHaveCount(0)
  await b.reload()
  await expect(b.getByText(/经核验隐藏该条内容/)).toBeVisible()
  await staff.close()
  expect(errors).toEqual([])
  await phone.close()
})

test('刷新时收到消息，旧房间列表不能清掉未读，回到底部才标为已读', async ({ page, browser }) => {
  test.setTimeout(90000)
  await page.setViewportSize({ width: 1280, height: 850 })
  const peer = await browser.newPage()
  const captain = await member(page, '群聊队长')
  const applicant = await member(peer, '群聊伙伴')
  const title = '网页学习小组'
  const team = await captain('/teams', {
    title,
    category: 'project',
    capacity: 3,
    skills: '网页',
    tasks: '实现页面',
    schedule: '周六',
    deadline: new Date(Date.now() + 86400000).toISOString(),
  })
  const app = await applicant('/teams/' + team + '/applications', {
    intro: '设计',
    skills: '绘图',
    reason: '共同学习',
  })
  await captain('/applications/' + app + '/decision', { decision: 'approve', version: 1 })
  for (const p of [page, peer]) {
    await p.goto('/messages')
    await p.getByRole('link', { name: new RegExp(title) }).click()
    await expect(p.getByText(/实时连接/)).toBeVisible()
  }
  const send = async (body: string) => {
    await peer.getByLabel('群消息', { exact: true }).fill(body)
    await peer.getByRole('button', { name: '发送', exact: true }).click()
    await expect(page.locator('.bubble p').last()).toHaveText(body)
  }
  const summary = async () => (await (await page.request.get('/api/v1/rooms')).json()).data.rooms[0]
  // Wait for the automatic refresh triggered by the initial read before holding a manual refresh.
  const initialRead = page.waitForResponse(
    async (response) =>
      response.url().endsWith('/api/v1/rooms') &&
      (await response.json()).data.rooms[0].last_read_seq === '1',
  )
  await send('本周讨论主题与进度\n'.repeat(40).trim())
  await initialRead
  const log = page.getByRole('log')
  await log.evaluate((el) => (el.scrollTop = 0))
  await expect(page.getByRole('button', { name: '回到最新' })).toBeVisible()

  // Hold the real HTTP snapshot while the existing socket delivers the next message.
  let release!: () => void
  const held = new Promise<void>((resolve) => (release = resolve))
  let captured!: (count: number) => void
  const snapshot = new Promise<number>((resolve) => (captured = resolve))
  await page.route(
    '**/api/v1/rooms',
    async (route) => {
      const response = await route.fetch()
      captured((await response.json()).data.rooms[0].unread)
      await held
      await route.fulfill({ response })
    },
    { times: 1 },
  )
  const delivered = page.waitForResponse('**/api/v1/rooms')
  const jump = page.getByRole('button', { name: '1 条新消息' })
  try {
    await page.getByRole('button', { name: '刷新群聊' }).click()
    expect(await snapshot).toBe(0)
    await send('请查看新进度')
    await expect(jump).toBeVisible()
  } finally {
    release()
  }
  await (await delivered).finished()
  await page.waitForTimeout(900)
  expect((await summary()).unread).toBe(1)
  expect(await log.evaluate((el) => el.scrollTop)).toBe(0)
  await expect(page.locator('.room-link .unread')).toHaveText('1')
  await expect(page.getByTestId('unread')).toHaveText('1')
  await jump.click()
  await expect.poll(async () => (await summary()).unread).toBe(0)
  await expect(page.getByTestId('unread')).toHaveCount(0)
  await expect(page.locator('.room-link .unread')).toHaveCount(0)
  await expect(jump).toHaveCount(0)
  await peer.close()
})
