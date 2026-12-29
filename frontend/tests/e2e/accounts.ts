import { expect, type Page } from '@playwright/test'
import { AxeBuilder } from '@axe-core/playwright'
import { execFileSync } from 'node:child_process'
import { randomInt, randomUUID } from 'node:crypto'
import { received } from './mail'
const password = 'Synthetic-Meeting-2026'
export async function register(page: Page, nickname: string) {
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
export async function login(page: Page, email: string) {
  await page.locator('#email').fill(email)
  await page.locator('#password').fill(password)
  await page.getByRole('button', { name: '登录', exact: true }).click()
}
export async function audit(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth === innerWidth)).toBe(true)
  const a = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze()
  expect(a.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])).toEqual([])
}

export async function member(page: Page, name: string) {
  const email = await register(page, name)
  await page.goto('/login')
  await login(page, email)
  await expect(page.getByRole('link', { name: '队伍群聊', exact: true })).toBeVisible()
  const me = await page.request.get('/api/v1/me')
  const csrf = (await me.json()).data.csrf_token as string
  return async (path: string, data: object) => {
    const response = await page.request.post('/api/v1' + path, {
      data,
      headers: {
        Origin: 'http://127.0.0.1:5173',
        'X-CSRF-Token': csrf,
        'Idempotency-Key': randomUUID(),
      },
    })
    expect(response.status(), path).toBe(200)
    return (await response.json()).data as string
  }
}

export async function moderator(page: Page, nickname: '消息核验员' | '反馈核验员') {
  const db = new URL(process.env.DATABASE_URL ?? '').pathname.slice(1)
  if (!/^ca_browser_[a-f0-9]{32}$/.test(db)) throw Error('Requires isolated browser database')
  const email = await register(page, nickname)
  if (!/^\d+@qq\.com$/.test(email)) throw Error('Invalid synthetic email')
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
    `UPDATE users SET role='admin' WHERE email_key='${email}'`,
  ])
  await page.goto('/admin/reports')
  await login(page, email)
  await expect(page.getByRole('heading', { name: '反馈与治理' })).toBeVisible()
}
