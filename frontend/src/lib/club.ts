import { onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { ApiFailure, explain, readData } from './api'

export type Club = {
  intro: string
  directions: string
  recruiting: boolean
  steps: string
  channel: string
  channel_url: string
  version: number
}
export type Question = {
  label: string
  kind: 'text' | 'single' | 'multiple'
  required: boolean
  options: string[]
}
export type Activity = {
  title: string
  version: number
  description: string
  place: string
  eligibility: string
  starts_at: string
  ends_at: string
  mode: 'form' | 'external' | 'none'
  signup_start: string | null
  signup_end: string | null
  signup_url: string
  questions: Question[]
  team_keyword: string
  recap: string
  published: boolean
}
export type Managed = { id: string; locked: boolean; registrations: number; activity: Activity }
export type Published = {
  id: string
  server_time: string
  state: 'none' | 'open' | 'upcoming' | 'closed'
  activity: Activity
}
export type Feed = { items: Published[]; retrospective: boolean }
export const labels = {
  open: '报名中',
  upcoming: '报名未开始',
  closed: '报名已结束',
  none: '无需报名',
}
export const kinds = { text: '简答', single: '单选', multiple: '多选' }
export function safeLink(link: string) {
  try {
    const u = new URL(link)
    return link.startsWith('https://') &&
      !u.username &&
      !u.password &&
      u.hostname.includes('.') &&
      !/^[0-9.]+$|\.(local|localhost)\.?$/i.test(u.hostname) &&
      !/[\s\\]/.test(link)
      ? u.href
      : ''
  } catch {
    return ''
  }
}
export function beijing(iso: string) {
  return new Date(Date.parse(iso) + 8 * 3600000).toISOString().slice(0, 16).replace('T', ' ')
}
export function displayDate(start: string, end: string) {
  const a = beijing(start),
    b = beijing(end)
  return a + ' – ' + (a.slice(0, 10) === b.slice(0, 10) ? b.slice(11) : b)
}
export function localInput(iso: string | null) {
  return iso ? beijing(iso).replace(' ', 'T') : ''
}
export function toUTC(local: string) {
  return new Date(local + '+08:00').toISOString()
}

export function useResource<T>(path: `/api/v1/${string}`, events?: (data: T) => Published[]) {
  const data = shallowRef<T>()
  const error = ref('')
  const loading = ref(true)
  let controller: AbortController | undefined
  let alarm: ReturnType<typeof setTimeout> | undefined
  async function load() {
    controller?.abort()
    clearTimeout(alarm)
    controller = new AbortController()
    const { signal } = controller
    loading.value = true
    error.value = ''
    try {
      const next = (await readData(path, { signal })) as T
      if (signal.aborted) return
      if (!next || typeof next !== 'object') throw new ApiFailure(502)
      if (events) {
        const rows = events(next)
        for (const { activity: a, server_time, state, id } of rows) {
          if (
            !a ||
            !id ||
            !Array.isArray(a.questions) ||
            !Object.hasOwn(labels, state) ||
            [server_time, a.starts_at, a.ends_at, a.signup_start, a.signup_end].some(
              (t) => t !== null && !Number.isFinite(Date.parse(t)),
            )
          )
            throw new ApiFailure(502)
        }
        const waits = rows
          .flatMap(({ activity: a, server_time }) =>
            [a.signup_start, a.signup_end, a.ends_at].map((t) =>
              t ? Date.parse(t) - Date.parse(server_time) : 0,
            ),
          )
          .filter((n) => n > 0)
        if (waits.length) alarm = setTimeout(load, Math.min(2_000_000_000, Math.min(...waits) + 50))
      }
      data.value = next
    } catch (e) {
      if (!signal.aborted) {
        error.value = explain(e)
        data.value = undefined
      }
    } finally {
      if (!signal.aborted) loading.value = false
    }
  }
  function refresh() {
    if (document.visibilityState === 'visible') void load()
  }
  onMounted(() => {
    void load()
    if (events) document.addEventListener('visibilitychange', refresh)
  })
  onUnmounted(() => {
    controller?.abort()
    clearTimeout(alarm)
    document.removeEventListener('visibilitychange', refresh)
  })
  return { data, error, loading, load }
}
export function answerProblem(q: Question, answers: string[]) {
  if (!answers.length || answers.every((item) => !item.trim()))
    return q.required ? '请填写本题。' : ''
  if (q.kind === 'text' && (answers[0]?.length ?? 0) > 300) return '简答最多 300 个字符。'
  if (
    q.kind === 'text' &&
    /学号|身份证|证件号|手机号|手机号码|电话|联系方式|微信|邮箱|qq|@|密码|银行卡|\d{5}/i.test(
      answers
        .join('')
        .normalize('NFKC')
        .replace(/[^\p{L}\p{N}@]/gu, ''),
    )
  )
    return '请移除个人证件、联系方式或连续长数字。'
  return ''
}
