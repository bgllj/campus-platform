import { expect, type APIRequestContext } from '@playwright/test'
export async function received(request: APIRequestContext, email: string, subject: string) {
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
