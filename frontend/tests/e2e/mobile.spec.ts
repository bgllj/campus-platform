import { test, expect, type Page } from '@playwright/test'
import { audit, login, member, register } from './accounts'

test.use({ hasTouch: true, isMobile: true, viewport: { width: 375, height: 812 } })

async function swipe(page: Page, direction: 'left' | 'right', rail = page.locator('.swipe-rail')) {
  const box = (await rail.boundingBox())!
  const session = await page.context().newCDPSession(page)
  try {
    for (let n = 0; n <= 10; n++) {
      const fraction = 0.15 + 0.07 * n
      await session.send('Input.dispatchTouchEvent', {
        type: n === 0 ? 'touchStart' : 'touchMove',
        touchPoints: [
          {
            x: box.x + box.width * (direction === 'left' ? 1 - fraction : fraction),
            y: box.y + box.height / 2,
          },
        ],
      })
      await page.waitForTimeout(16)
    }
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } finally {
    await session.detach()
  }
}

async function withCards(page: Page) {
  const now = new Date().toISOString()
  const deadline = new Date(Date.now() + 86400000).toISOString()
  await page.route('**/api/v1/activities', (r) =>
    r.fulfill({ json: { data: { items: [], retrospective: false } } }),
  )
  await page.route('**/api/v1/teams?**', (r) =>
    r.fulfill({
      json: {
        data: [1, 2, 3].map((n) => ({
          id: 'ae052bdd-430a-40ad-9dd4-d44b80d2701' + n,
          title: '招募示例 ' + n,
          category: 'project',
          module_name: '项目开发',
          module_enabled: true,
          ride: null,
          state: 'open',
          vacancies: 2,
          deadline,
          skills: '前端设计',
          schedule: '周末',
        })),
        meta: { has_more: false, as_of: now },
      },
    }),
  )
  await page.goto('/')
  await expect(page.locator('.team-cards [data-slide]')).toHaveCount(3)
  await expect(page.getByText('近期活动筹备中')).toBeInViewport()
}

test('手机左右滑动逐项停靠、跨区跳转、箭头和桌面切换', async ({ page }) => {
  await withCards(page)
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const visible = async (title: string) => {
    await expect(
      page.getByText(title, { exact: true }).locator('xpath=ancestor-or-self::*[@data-slide][1]'),
    ).toBeInViewport({ ratio: 0.999 })
    await expect(page.locator('[data-slide]:not([inert])')).toHaveCount(1)
    expect(await page.evaluate(() => [scrollX, scrollY])).toEqual([0, 0])
  }
  await swipe(page, 'left')
  await visible('招募示例 1')
  await expect(button('最新招募')).toHaveAttribute('aria-pressed', 'true')
  await swipe(page, 'left')
  await visible('招募示例 2')
  await swipe(page, 'right')
  await visible('招募示例 1')
  await button('下一项，协会动态').tap()
  await visible('招募示例 2')
  await button('入会指南').tap()
  await expect(page.locator('#join')).toBeInViewport({ ratio: 0.999 })
  await button('近期活动').tap()
  await visible('近期活动筹备中')
  await audit(page)
  await page.setViewportSize({ width: 1280, height: 900 })
  await expect(page.locator('[inert]')).toHaveCount(0)
  await expect(page.locator('.swipe-tabs')).toHaveCount(0)
  await expect(page.getByRole('region', { name: '探索入口' })).toBeVisible()
  await expect(page.locator('.swipe-rail')).not.toHaveAttribute('style', /height/)
})

test('浏览器打断横移动画后仍能进入所选分区', async ({ page }) => {
  await withCards(page)
  const rail = page.locator('.swipe-rail')
  await rail.evaluate((el) => {
    // Cancel only the first smooth transition, as with a concurrent focus change.
    el.scrollTo = function (options?: ScrollToOptions | number, y?: number) {
      delete (el as Partial<HTMLElement>).scrollTo
      if (typeof options === 'number') el.scrollTo(options, y ?? 0)
      else if (options?.behavior !== 'smooth') el.scrollTo(options)
    }
  })
  const tab = page.getByRole('button', { name: '最新招募', exact: true })
  await tab.tap()
  await expect(page.getByText('招募示例 1')).toBeInViewport({ ratio: 1 })
  await expect(tab).toHaveAttribute('aria-pressed', 'true')
  await expect(rail.locator('[data-slide]:not([inert])')).toHaveCount(1)
})

test('窄屏招募列表支持键盘、减少动态效果和触摸操作', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize({ width: 320, height: 667 })
  await withCards(page)
  const rail = page.locator('.swipe-rail')
  await rail.press('End')
  await expect(page.locator('#join')).toBeInViewport()
  await rail.press('Home')
  await expect(page.getByText('近期活动筹备中')).toBeInViewport()
  await page.goto('/teams')
  await expect(page.getByText('招募示例 1')).toBeInViewport()
  await rail.press('ArrowRight')
  await expect(page.getByText('招募示例 2')).toBeInViewport()
  await swipe(page, 'right')
  await expect(page.getByText('招募示例 1')).toBeInViewport({ ratio: 1 })
  await audit(page)
})

test('手机发起招募保留草稿并把焦点移回首个无效字段', async ({ page }) => {
  const user = await register(page, '表单体验同学')
  await page.goto('/teams/new')
  await login(page, user)
  const next = page.getByRole('button', { name: '下一步' })
  await expect(next).toBeInViewport({ ratio: 1 })
  await page.getByLabel('招募标题').fill('社团作品集')
  await next.click()
  await page.getByLabel('协作时间').fill('周六')
  await page.getByRole('button', { name: '预览招募' }).click()
  await expect(page.getByLabel('所需技能')).toBeFocused()
  await expect(page.getByLabel('招募标题')).toHaveValue('社团作品集')
  await page.getByLabel('所需技能').fill('版式设计')
  await page.getByLabel('任务与分工').fill('整理和编排作品')
  await next.click()
  await expect(page.getByLabel('协作时间')).toHaveValue('周六')
  await page
    .getByLabel('截止时间')
    .fill(new Date(Date.now() + 86400000).toISOString().slice(0, 10) + 'T20:00')
  await audit(page)
  await page.getByRole('button', { name: '预览招募' }).click()
  await expect(page.getByRole('heading', { name: '发布预览' })).toBeFocused()
  await page.getByRole('button', { name: '继续编辑' }).click()
  await expect(page.getByLabel('所需技能')).toHaveValue('版式设计')
})

test('小屏队伍管理首屏和横滑后的审批按钮避开固定底栏', async ({ page, browser }) => {
  test.setTimeout(120000)
  page.on('dialog', (dialog) => dialog.accept())
  const captain = await member(page, '项目队长')
  const team = await captain('/teams', {
    title: '移动开发小组',
    category: 'project',
    capacity: 3,
    skills: '前端',
    tasks: '页面设计',
    schedule: '周六',
    deadline: new Date(Date.now() + 86400000).toISOString(),
  })
  for (const nickname of ['小林', '小李']) {
    const peer = await browser.newPage()
    const apply = await member(peer, nickname)
    await apply('/teams/' + team + '/applications', {
      intro: '大一同学',
      skills: '前端',
      reason: '一起学习',
    })
    await peer.close()
  }
  const rail = page.getByRole('group', { name: '待审批申请', exact: true })
  const card = rail.locator('article:not([inert])')
  const approve = card.getByRole('button', { name: '通过申请' })
  const reject = card.getByRole('button', { name: '拒绝申请' })
  const active = card.locator('strong')
  const checkButtons = async () => {
    await expect(card).toBeInViewport({ ratio: 0.99 })
    await expect(approve).toHaveCount(1)
    await expect(reject).toHaveCount(1)
    await expect
      .poll(() =>
        rail.evaluate((el) => {
          const top = document
            .querySelector('nav[aria-label="主导航"]')!
            .getBoundingClientRect().top
          return [...el.querySelectorAll('article:not([inert]) button')].map((button) => {
            const box = button.getBoundingClientRect()
            const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
            return { visible: box.top >= 0 && box.bottom < top, hit: button.contains(hit) }
          })
        }),
      )
      .toEqual([
        { visible: true, hit: true },
        { visible: true, hit: true },
      ])
    expect(await page.evaluate(() => scrollY)).toBe(0)
  }

  for (const [width, height] of [
    [375, 812],
    [320, 640],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const delay of [0, 1100]) {
      await test.step(width + 'px · 加载延迟 ' + delay + 'ms', async () => {
        let delayed = false
        if (delay)
          await page.route(
            '**/teams/*/applications?*',
            async (route) => {
              const response = await route.fetch()
              await page.waitForTimeout(delay)
              delayed = true
              await route.fulfill({ response })
            },
            { times: 1 },
          )
        await page.goto('/teams/' + team)
        await page.getByRole('button', { name: '队伍管理' }).tap()
        await expect(active).toBeVisible()
        expect(delayed).toBe(delay > 0)
        const first = await active.innerText()
        await page.waitForTimeout(900)
        await checkButtons()
        await swipe(page, 'left', rail)
        await expect(active).not.toHaveText(first)
        await checkButtons()
        await rail.focus()
        await page.keyboard.press('Tab')
        await expect(approve).toBeFocused()
        await page.keyboard.press('Tab')
        await expect(reject).toBeFocused()
        await checkButtons()
      })
    }
  }
  const rejected = await active.innerText()
  await reject.tap()
  await expect(rail.getByRole('article')).toHaveCount(1)
  const accepted = await active.innerText()
  expect(accepted).not.toBe(rejected)
  await checkButtons()
  await approve.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByText('暂无待审批申请。')).toBeVisible()
  await expect(page.locator('.roster')).toContainText('已加入 2 / 3 人')
  await expect(page.locator('.roster')).toContainText(accepted)
  await expect(page.locator('.roster')).not.toContainText(rejected)
})
