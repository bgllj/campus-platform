import { test, expect } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { register, login, audit } from './accounts'

test('指定负责人在桌面与手机任免管理员、查看记录和免审发布', async ({ page, browser }) => {
  test.setTimeout(120000)
  const db = new URL(process.env.DATABASE_URL ?? '').pathname.slice(1)
  if (!/^ca_browser_[a-f0-9]{32}$/.test(db)) throw Error('Requires isolated browser database')
  const owner = await register(page, '角色负责人')
  if (!/^\d+@qq\.com$/.test(owner)) throw Error('Invalid synthetic email')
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
    `UPDATE users SET role='super_admin' WHERE email_key='${owner}'`,
  ])
  const other = await browser.newPage()
  const colleague = await register(other, '新任组员')
  await other.goto('/login')
  await login(other, colleague)
  await expect(other.getByRole('link', { name: '队伍群聊', exact: true })).toBeVisible()
  page.on('dialog', (d) => d.accept())
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await page.goto('/admin/users')
  await login(page, owner)
  await expect(page.getByText('当前账号')).toBeVisible()
  await audit(page)
  await page.setViewportSize({ width: 375, height: 812 })
  await page.getByRole('searchbox').fill('新任')
  await button('搜索').click()
  await expect(page.getByText('当前账号')).toHaveCount(0)
  await button('设置角色 新任组员').click()
  await page.getByLabel('新角色').selectOption('super_admin')
  await expect(page.getByLabel('再次输入目标账号编号')).toBeVisible()
  await audit(page)
  await page.getByLabel('新角色').selectOption('admin')
  await button('确认变更').click()
  await expect(page.getByText(/原登录会话已撤销/)).toBeVisible()
  expect((await other.request.get('/api/v1/me')).status()).toBe(401)
  await other.goto('/admin/users')
  await login(other, colleague)
  await expect(other.getByText('仅超级管理员可访问此页面。')).toBeVisible()
  expect((await other.request.get('/api/v1/admin/users')).status()).toBe(403)
  await button('任免记录').click()
  await expect(page.getByText('普通会员 → 管理员')).toBeVisible()
  await audit(page)
  await button('返回用户列表').click()
  await button('设置角色 新任组员').click()
  await page.getByLabel('新角色').selectOption('member')
  await button('确认变更').click()
  await expect(page.getByText(/原登录会话已撤销/)).toBeVisible()
  expect((await other.request.get('/api/v1/me')).status()).toBe(401)
  await other.close()
  await page.goto('/tools/new')
  await page.getByLabel('工具原址').fill('https://tools.example.org/synthetic')
  await page.getByLabel('工具名称').fill('图表实验室')
  await page.getByLabel('使用体验').fill('可在浏览器里从数据表生成图表，颜色主题易于调整。')
  await page.getByLabel('一句话用途').fill('直接预览统计图表')
  await page.getByLabel('标签', { exact: true }).fill('图表,数据')
  await page.getByLabel('适用场景').fill('课程报告中的趋势分析')
  await page.getByLabel('首次操作').fill('选择示例数据并预览折线图')
  await page.getByLabel('费用说明').fill('免费')
  await page.getByLabel(/已实际打开/).check()
  await audit(page)
  await button('核验并免审发布').click()
  await expect(page.getByText('工具已免审发布。')).toBeVisible()
  await page.getByRole('link', { name: '查看我的投稿' }).click()
  await page.getByRole('link', { name: /查看收录详情/ }).click()
  await expect(page.getByText(/免审发布/)).toBeVisible()
  await page.setViewportSize({ width: 1280, height: 850 })
  await page.goto('/teams/new')
  await page.getByLabel('招募标题').fill('协会开发实践小组')
  await page.getByLabel('所需技能').fill('交互设计和网页开发')
  await page.getByLabel('任务与分工').fill('一起实践网页设计，完成原型设计和页面开发。')
  await page.getByLabel('协作时间').fill('每周六下午，在校内讨论')
  await page.getByLabel('总容量').fill('3')
  await page
    .getByLabel('截止时间')
    .fill(new Date(Date.now() + 5 * 86400000).toISOString().slice(0, 10) + 'T19:00')
  await button('预览招募').click()
  await button('确认发布').click()
  await expect(page.getByText('免审发布', { exact: true })).toBeVisible()

  await page.setViewportSize({ width: 375, height: 812 })
  await page.goto('/teams/carpool/new')
  const day = new Date(Date.now() + 3 * 86400000).toISOString().slice(0, 10)
  await page.getByLabel('出发地', { exact: true }).fill('学校北门')
  await page.getByLabel('目的地', { exact: true }).fill('客运中心')
  await page.getByLabel('出发时间').fill(day + 'T09:30')
  await button('预览行程').click()
  await expect(page.getByText(/本人行程将免审发布/)).toBeVisible()
  await button('确认发布').click()
  await expect(page.getByText('免审发布', { exact: true })).toBeVisible()
})
