import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { ApiFailure, explain, readData } from './api'

export type Account = {
  id: string
  nickname: string
  avatar_path: string | null
  avatar_consent: boolean
  email_verified: true
  role: 'member' | 'admin' | 'super_admin'
  csrf_token: string
}

export const avatarPattern = /^\/api\/v1\/avatars\/[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/i
export function parseAccount(input: unknown): Account {
  const v = input as Partial<Account> | undefined
  if (
    !v ||
    typeof v.id !== 'string' ||
    typeof v.nickname !== 'string' ||
    v.email_verified !== true ||
    typeof v.avatar_consent !== 'boolean' ||
    (v.role !== 'member' && v.role !== 'admin' && v.role !== 'super_admin') ||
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
const destinations = new Set([
  '/',
  '/teams',
  '/teams/new',
  '/teams/carpool',
  '/teams/carpool/new',
  '/admin/team-modules',
  '/me/teams',
  '/me/applications',
  '/me/reports',
  '/admin/teams',
  '/admin/users',
  '/admin/reports',
  '/tools',
  '/tools/new',
  '/me/tool-submissions',
  '/me/tool-feedback',
  '/admin/tools',
  '/admin/tool-modules',
  '/me',
  '/messages',
  '/notifications',
  '/dev',
])
export function returnPath(value: unknown) {
  return typeof value === 'string' &&
    (destinations.has(value) ||
      value === '/admin/club' ||
      /^\/(?:messages|tools)\/[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i.test(value) ||
      /^\/teams\/[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}(?:\/edit|#apply|#discussion)?$/i.test(
        value,
      ) ||
      /^\/activities\/[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}(?:#signup)?$/i.test(value))
    ? value
    : '/me'
}

export const useAccount = defineStore('account', () => {
  const profile = ref<Account | null>(null)
  const state = ref<'unknown' | 'pending' | 'ready' | 'unavailable' | 'denied'>('unknown')
  const errorMessage = ref('')
  const note = ref('')
  let revision = 0
  let active: AbortController | undefined

  function invalidate() {
    active?.abort()
    return ++revision
  }
  async function restore(background = false) {
    const version = invalidate()
    active = new AbortController()
    if (!background || state.value !== 'ready') state.value = 'pending'
    errorMessage.value = ''
    try {
      const current = parseAccount(await readData('/api/v1/me', { signal: active.signal }))
      if (version !== revision) return false
      profile.value = current
      state.value = 'ready'
    } catch (error) {
      if (version !== revision) return false
      profile.value = null
      const status = error instanceof ApiFailure ? error.status : 0
      state.value = status === 401 ? 'ready' : status === 403 ? 'denied' : 'unavailable'
      if (status !== 401) errorMessage.value = explain(error)
    }
    return true
  }
  async function save(nickname: string, avatar_consent: boolean) {
    const current = profile.value
    if (!current) throw new ApiFailure(401)
    const version = invalidate()
    const result = parseAccount(
      await readData('/api/v1/me', {
        method: 'PATCH',
        csrf: current.csrf_token,
        body: { nickname, avatar_consent },
      }),
    )
    if (version !== revision || current.id !== result.id) throw new ApiFailure(409)
    profile.value = result
  }
  function clear() {
    invalidate()
    state.value = 'ready'
    errorMessage.value = ''
    profile.value = null
  }
  function announceChange() {
    if (typeof BroadcastChannel === 'undefined') return
    const channel = new BroadcastChannel('association-session')
    channel.postMessage('refresh')
    channel.close()
  }
  const isSuper = computed(() => profile.value?.role === 'super_admin')
  const isAdmin = computed(() => isSuper.value || profile.value?.role === 'admin')
  return {
    profile,
    isAdmin,
    isSuper,
    state,
    errorMessage,
    note,
    restore,
    save,
    clear,
    announceChange,
  }
})
