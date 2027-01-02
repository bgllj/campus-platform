import { expect, it } from 'vitest'
import { emailValid, nicknameValid, parseAccount, returnPath } from '@/lib/account'
it('数字 QQ 邮箱校验与服务端一致', () => {
  expect(emailValid(' 123456@QQ.COM ')).toBe(true)
  for (const input of [
    '01234@qq.com',
    '123４@qq.com',
    'user@qq.com',
    '123@qq.com.net',
    '12+3@qq.com',
  ])
    expect(emailValid(input)).toBe(false)
})
it('昵称阻止联系方式及全角数字混淆', () => {
  expect(nicknameValid('小明_03')).toBe(true)
  for (const name of ['q q123', '１２３ ４５', '邮箱@站点', '---', '微信号', 'abc.域名'])
    expect(nicknameValid(name)).toBe(false)
})
it('登录回跳仅允许站内已知目标', () => {
  expect(returnPath('/dev')).toBe('/dev')
  expect(returnPath('/admin/users')).toBe('/admin/users')
  for (const next of ['//example.org', 'https://example.org', '/login', null, ['/dev']])
    expect(returnPath(next)).toBe('/me')
})
it('资料只保留白名单字段和不透明头像地址', () => {
  const mock = {
    id: 'u',
    nickname: '小明',
    email_verified: true,
    avatar_consent: true,
    role: 'member',
    csrf_token: 'a'.repeat(64),
    email: 'private',
  }
  const path = '/api/v1/avatars/8f9af033-a3e0-47b9-8b7d-056a5be425fe'
  expect(parseAccount({ ...mock, avatar_path: path }).avatar_path).toBe(path)
  expect(parseAccount({ ...mock, avatar_path: path, avatar_consent: false }).avatar_path).toBeNull()
  expect(
    parseAccount({ ...mock, avatar_path: 'https://example.org/?id=123456' }).avatar_path,
  ).toBeNull()
  expect(parseAccount({ ...mock, role: 'super_admin' }).role).toBe('super_admin')
  expect(parseAccount(mock)).not.toHaveProperty('email')
  expect(() => parseAccount({ ...mock, role: 'unexpected' })).toThrow()
})
