import { expect, type Page } from '@playwright/test'
import { AxeBuilder } from '@axe-core/playwright'
import { randomInt } from 'node:crypto'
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
