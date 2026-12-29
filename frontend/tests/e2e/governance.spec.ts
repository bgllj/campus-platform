import { test, expect, type Page } from '@playwright/test'
import { audit, moderator, member } from './accounts'
const button = (p: Page, name: string) => p.getByRole('button', { name, exact: true })
test('手机反馈及用户举报、管理员处置、禁言复核解除与审计', async ({ page, browser }) => {
  test.setTimeout(170000)
  const staff = await browser.newContext()
  const phone = await browser.newContext({
    viewport: { width: 375, height: 812 },
    hasTouch: true,
    isMobile: true,
  })
  const reporter = await phone.newPage(),
    admin = await staff.newPage()
  admin.on('dialog', (d) => d.accept())
  const owner = await member(page, '小组负责人')
  const team = await owner('/teams', {
    title: '网站排版讨论',
    category: 'project',
    capacity: 3,
    skills: '排版',
    tasks: '设计活动页面',
    schedule: '周日',
    deadline: new Date(Date.now() + 86400000).toISOString(),
  })
  await member(reporter, '意见提交人')
  await reporter.goto('/admin/reports')
  await expect(reporter.getByText('没有访问权限')).toBeVisible()
  await reporter.goto('/me/reports')
  await button(reporter, '反馈异常').click()
  await reporter.getByLabel('问题说明').fill('小屏操作按钮位置异常')
  await audit(reporter)
  await button(reporter, '提交反馈').click()
  await expect(reporter.getByText('等待处理')).toBeVisible()
  await reporter.goto('/teams/' + team)
  await button(reporter, '举报招募').click()
  await reporter.getByLabel('举报对象').selectOption({ label: '发布者账号' })
  await button(reporter, '提交举报').click()
  await expect(reporter.getByText(/已收到举报/)).toBeVisible()
  await moderator(admin, '反馈核验员')
  await audit(admin)
  const open = async (topic: string) =>
    admin
      .getByRole('article')
      .filter({ hasText: topic })
      .getByRole('button', { name: '领取案件' })
      .first()
      .click()
  await open('其他异常')
  await expect(admin.getByText(/小屏操作按钮位置异常/)).toBeVisible()
  await admin.getByLabel('处理理由').fill('已记录并修正位置')
  await button(admin, '记录结果并结案').click()
  await expect(admin.getByText(/处理结果已保存/)).toBeVisible()
  await open('用户违规')
  await expect(admin.getByText(/小组负责人/)).toBeVisible()
  await admin.getByLabel('账号处置').selectOption('mute')
  await admin.getByLabel('处理理由').fill('核查完毕，已限制发言')
  await audit(admin)
  await button(admin, '处罚并结案').click()
  await expect(admin.getByText(/处理结果已保存/)).toBeVisible()
  await page.goto('/me/reports')
  await expect(page.getByText(/账号禁言至/)).toBeVisible()
  await reporter.goto('/me/reports')
  await expect(reporter.getByText(/已限制发言/)).toBeInViewport()
  await button(admin, '有效处罚').click()
  await admin.getByLabel('解除理由').fill('复核通过')
  await button(admin, '解除处罚').click()
  await expect(admin.getByText(/处罚已解除/)).toBeVisible()
  await button(admin, '审计记录').click()
  await expect(admin.getByRole('heading', { name: '解除处罚' }).first()).toBeVisible()
  await expect(admin.getByText(/限制发言/)).toHaveCount(0)
  await page.reload()
  await expect(page.getByText('暂无举报记录')).toBeVisible()
  await expect(page.getByText(/账号禁言至/)).toHaveCount(0)
  await phone.close()
  await staff.close()
})
