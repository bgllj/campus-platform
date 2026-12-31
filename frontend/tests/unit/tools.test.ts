import { expect, it } from 'vitest'
import { publicUrl, splitTags, toolQuery } from '@/lib/tools'
import { returnPath } from '@/lib/account'
it('工具地址仅接受不含凭据的公开 HTTPS 链接', () => {
  expect(publicUrl('https://Docs.example.org/guide')).toBe('https://docs.example.org/guide')
  for (const x of [
    'javascript:void(0)',
    'http://example.org',
    'https://intranet',
    'https://127.1',
    'https://service.local',
    'https://example.org/?token=secret',
    'https://x:y@host.example.org',
    'https://host.example.org:3000',
  ])
    expect(publicUrl(x)).toBe('')
})
it('组合搜索按文本编码并限制分类', () => {
  expect(splitTags('JSON、 接口测试，测试, ')).toEqual(['JSON', '接口测试', '测试'])
  const code = 'a47124c7-038d-476f-b8c2-58c77eb72ef7'
  const modules = [{ code: 'development' }, { code }]
  expect(toolQuery('', code, 1, modules)).toContain('category=' + code)
  expect(toolQuery('', code, 1, [])).not.toContain('category')
  const parts = new URL(
    toolQuery(' C++ & Git ', 'development', 2, modules),
    'https://local.example.org',
  ).searchParams
  expect(parts.get('category')).toBe('development')
  expect(parts.get('q')).toBe('C++ & Git')
  expect(parts.get('page')).toBe('2')
  expect(toolQuery('', 'constructor', 1, modules)).not.toContain('category')
})
it('登录回跳到工具详情和本人记录，不接受任意外跳参数', () => {
  const detail = '/tools/00000000-1111-2222-3333-000000000000'
  for (const p of [
    detail,
    '/tools/new',
    '/me/tool-submissions',
    '/me/tool-feedback',
    '/admin/tools',
    '/admin/tool-modules',
  ])
    expect(returnPath(p)).toBe(p)
  for (const p of [
    detail + '/visit',
    detail + '?url=https://example.org',
    '/tools/1',
    '/tools/new?next=//evil',
  ])
    expect(returnPath(p)).toBe('/me')
})
