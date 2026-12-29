import { test, expect, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { register, login, audit } from './accounts'

test('工具先审后发、手机投稿和反馈、首页同步与旧链接撤销', async ({ page, browser }) => {
  test.setTimeout(125000)
  const db = new URL(process.env.DATABASE_URL ?? '').pathname.slice(1)
  if (!/^ca_browser_[a-f0-9]{32}$/.test(db)) throw Error('Requires isolated browser database')
  const author = await browser.newContext({
    viewport: { width: 375, height: 812 },
    hasTouch: true,
    isMobile: true,
  })
  const staff = await browser.newContext()
  const phone = await author.newPage(),
    admin = await staff.newPage()
  const title = 'JSON 层级查看器',
    url = 'https://tools.example.org/json'
  const errors: string[] = []
  for (const p of [page, phone, admin]) {
    p.setDefaultTimeout(10000)
    p.on('pageerror', (e) => errors.push(e.message))
    p.on('dialog', (d) => d.accept())
  }
  const button = (p: Page, name: string) => p.getByRole('button', { name, exact: true })
  const user = await register(phone, '工具投稿员')
  const moderator = await register(admin, '工具核验员')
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
    "UPDATE users SET role='admin' WHERE nickname='工具核验员'",
  ])
  await phone.goto('/tools')
  await phone.getByRole('link', { name: '推荐工具', exact: true }).click()
  await login(phone, user)
  await phone.getByLabel('工具名称').fill(title)
  await phone.getByLabel('工具原址').fill('http://localhost')
  await phone.getByLabel('使用体验').fill('在手机上也能看清数据')
  await button(phone, '提交推荐').click()
  await expect(phone.getByText(/请填写公开的 HTTPS/)).toBeVisible()
  await phone.getByLabel('工具原址').fill(url)
  await button(phone, '提交推荐').click()
  await phone.getByRole('link', { name: '查看我的投稿' }).click()
  await expect(phone.getByText(/待审核/)).toBeVisible()
  await page.goto('/tools')
  await expect(page.getByText('还没有收录工具')).toBeVisible()
  await admin.goto('/admin/tools')
  await login(admin, moderator)
  await button(admin, '审核投稿').click()
  await button(admin, '退回修改').click()
  await admin.getByLabel('处理理由').fill('请说明用途')
  await button(admin, '退回投稿').click()
  await expect(admin.getByText(/投稿已退回/)).toBeVisible()
  await phone.reload()
  await expect(phone.getByText(/请说明用途/)).toBeVisible()
  await button(phone, '修改投稿').click()
  await phone.getByLabel('使用体验').fill('调试响应时定位嵌套字段')
  await button(phone, '重新提交').click()
  await expect(phone.getByText(/已重新提交/)).toBeVisible()
  await button(admin, '刷新工具队列').click()
  await button(admin, '审核投稿').click()
  await admin.getByLabel('一句话用途').fill('检查响应内容')
  await admin.getByLabel('标签', { exact: true }).fill('JSON，接口测试')
  await admin.getByLabel('适用场景').fill('调试设备数据')
  await admin.getByLabel('首次操作').fill('粘贴示例后格式化')
  await admin.getByLabel('费用说明').fill('免费')
  await admin.getByLabel('首页推荐位').selectOption({ label: '第 1 位' })
  await admin.getByLabel('处理理由').fill('已核对演示数据')
  await expect(button(admin, '审核通过并收录')).toBeDisabled()
  await admin.getByLabel(/已实际打开/).check()
  await button(admin, '审核通过并收录').click()
  await expect(admin.getByText('工具已收录。')).toBeVisible()
  await page.goto('/')
  await expect(page.getByRole('heading', { name: title })).toBeVisible()
  await page.getByRole('link', { name: /浏览全部工具/ }).click()
  await page.getByRole('searchbox', { name: '搜索工具' }).fill('接口测试')
  await button(page, '搜索').click()
  await expect(page).toHaveURL(/q=/)
  await expect(page.getByRole('heading', { name: title })).toBeVisible()
  await button(page, '文档协作').click()
  await expect(page.getByText('暂时没有符合条件的工具')).toBeVisible()
  await button(page, '清空筛选').click()
  await expect(page.getByRole('heading', { name: title })).toBeVisible()
  await audit(page)
  await page.getByRole('heading', { name: title }).click()
  const external = page.getByRole('link', { name: /访问 tools.example.org/ })
  await expect(external).toHaveAttribute('rel', /noreferrer/)
  const jump = (await external.getAttribute('href'))!
  const destination = await page.request.get(jump, { maxRedirects: 0 })
  expect(destination.status()).toBe(303)
  expect(destination.headers().location).toBe(url)
  const detail = page.url()
  await phone.goto('/tools')
  await expect(phone.getByRole('heading', { name: title })).toBeInViewport()
  await audit(phone)
  await phone.getByRole('heading', { name: title }).click()
  await expect(phone.getByRole('link', { name: /访问 tools.example.org/ })).toBeInViewport()
  await audit(phone)
  await phone.setViewportSize({ width: 320, height: 640 })
  const visit = phone.getByRole('link', { name: /访问 tools.example.org/ })
  const nav = phone.getByRole('navigation', { name: '主导航' })
  await expect(phone.getByRole('link', { name: '返回工具目录' })).toBeInViewport()
  const box = (await visit.boundingBox())!
  expect(box.y + box.height).toBeLessThanOrEqual((await nav.boundingBox())!.y)
  await phone.setViewportSize({ width: 375, height: 812 })
  await button(phone, '核验与反馈').click()
  await button(phone, '反馈失效').click()
  await phone.getByLabel('问题说明').fill('测试用原站无法打开')
  await button(phone, '提交反馈').click()
  await expect(phone.getByText(/已收到反馈/)).toBeVisible()
  await button(admin, '失效反馈').click()
  await expect(admin.getByText('测试用原站无法打开')).toBeVisible()
  await admin.getByLabel('处理结果').fill('已核实，暂停展示')
  await admin.getByLabel(/确认失效/).check()
  await button(admin, '下架并结案').click()
  await expect(admin.getByText(/工具已下架/)).toBeVisible()
  await phone.goto('/me/tool-feedback')
  await expect(phone.getByText(/已核实，暂停展示/)).toBeVisible()
  await page.goto(detail)
  await expect(page.getByText('工具暂不可用')).toBeVisible()
  await expect(external).toHaveCount(0)
  expect((await page.request.get(jump, { maxRedirects: 0 })).status()).toBe(404)
  await page.goto('/tools?q=json')
  await expect(page.getByText('暂时没有符合条件的工具')).toBeVisible()
  await page.goto('/')
  await expect(page.getByText('暂时没有推荐工具。')).toBeVisible()
  await expect(page.getByText(title)).toHaveCount(0)
  expect(errors).toEqual([])
  await author.close()
  await staff.close()
})
