import { defineStore } from 'pinia'
import { ref } from 'vue'
import { ApiFailure, readData } from './api'

export type Account = {
  id: string
  nickname: string
  avatar_path: string | null
  avatar_consent: boolean
  email_verified: true
  role: 'member' | 'admin'
  csrf_token: string
}

const avatarPattern = /^\/api\/v1\/avatars\/[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/i
export function parseAccount(input: unknown): Account {
  const v = input as Partial<Account> | undefined
  if (
    !v ||
    typeof v.id !== 'string' ||
    typeof v.nickname !== 'string' ||
    v.email_verified !== true ||
    typeof v.avatar_consent !== 'boolean' ||
    (v.role !== 'member' && v.role !== 'admin') ||
    typeof v.csrf_token !== 'string' ||
    !/^[a-f\d]{64}$/.test(v.csrf_token)
  ) {
    throw new Error('Invalid profile')
  }
  return {
    id: v.id,
    nickname: v.nickname,
    role: v.role,
    email_verified: true,
    avatar_consent: v.avatar_consent,
    csrf_token: v.csrf_token,
    avatar_path:
      v.avatar_consent && typeof v.avatar_path === 'string' && avatarPattern.test(v.avatar_path)
        ? v.avatar_path
        : null,
  }
}
export function emailValid(email: string) {
  return /^[1-9][0-9]{0,63}@qq\.com$/i.test(email.trim())
}
export function nicknameValid(name: string) {
  const clean = name.trim().normalize('NFKC')
  return (
    /^[\p{L}0-9 _·-]{1,24}$/u.test(clean) &&
    /[\p{L}0-9]/u.test(clean) &&
    (clean.match(/\d/g)?.length ?? 0) < 5 &&
    !/qq|微信|wechat|http|加群/i.test(clean.replace(/[ _·-]/g, ''))
  )
}
export function returnPath(value: unknown) {
  return value === '/dev' ? '/dev' : '/me'
}

export const useAccount = defineStore('account', () => {
  const profile = ref<Account | null>(null)
  let revision = 0
  async function restore() {
    const version = ++revision
    try {
      const result = parseAccount(await readData('/api/v1/me'))
      if (version === revision) profile.value = result
    } catch (error) {
      if (version === revision) profile.value = null
      if (!(error instanceof ApiFailure && error.status === 401)) throw error
    }
  }
  async function save(nickname: string, avatar_consent: boolean) {
    const version = ++revision
    const result = parseAccount(
      await readData('/api/v1/me', {
        method: 'PATCH',
        csrf: profile.value?.csrf_token,
        body: { nickname, avatar_consent },
      }),
    )
    if (revision === version) profile.value = result
  }
  function clear() {
    revision++
    profile.value = null
  }
  return { profile, restore, save, clear }
})
