import { ref, shallowRef, watch, onUnmounted } from 'vue'
import { readData, explain, ApiFailure } from './api'
import { useAccount } from './account'
export const categories = { competition: '比赛', project: '项目开发', study: '学习小组' }
export type Category = keyof typeof categories
export const states = {
  open: '招募中',
  full: '已满员',
  closed: '已主动关闭',
  expired: '已截止',
  removed: '已下架',
  paused: '暂停招募',
  dissolved: '已解散',
}
export const reviews = { pending: '待审核', approved: '审核通过', removed: '已下架' }
export const decision = {
  pending: '待审批',
  approved: '已通过',
  rejected: '未通过',
  expired: '已过期',
  withdrawn: '已撤回',
  cancelled: '招募已停止',
}
export type Draft = {
  title: string
  category: Category
  skills: string
  tasks: string
  schedule: string
  capacity: number
  deadline: string
  version?: number
}
export type Team = Draft & {
  id: string
  captain: string
  captain_public: string
  avatar_path: string | null
  creator: string
  member_count: number
  vacancies: number
  version: number
  revision: number
  state: keyof typeof states
  review: keyof typeof reviews
  member: boolean
  pending: boolean
  closed: boolean
  removed: boolean
  expired: boolean
  removal_reason: string | null
  updated_at: string
  published_at: string
}
export type Member = {
  id: string
  nickname: string
  user_public: string
  captain: boolean
  joined_at: string
  muted_until: string | null
}
export type Application = {
  id: string
  team_id: string
  title: string
  version: number
  nickname: string
  intro: string
  skills: string
  reason: string
  created_at: string
  state: keyof typeof decision
}
export type Post = {
  id: string
  root_id: string | null
  body: string | null
  nickname: string | null
  replying_to: string | null
  mine: boolean
  pinned: boolean
  likes: number
  liked: boolean
  replies: number
  created_at: string
}
export type Notice = {
  id: string
  team_id: string
  title: string
  kind: string
  seen: boolean
  created_at: string
}
export type Case = {
  id: string
  team_id: string
  revision: number
  comment_id: string | null
  explanation: string
  outcome: string | null
  excerpt: string | null
}
type ApiPath = `/api/v1/${string}`
type Page<T> = { data: T[]; meta: { has_more: boolean; as_of: string } }
export const warning = '请在站内交流。不要留下联系方式或链接，切勿转账或支付押金。'
export function risky(text: string) {
  return /https?|www|@|\.(com|cn|net|org|io|cc|xyz|site|top)\b|q[\W_]*q|微[\W_]*信|加[微v群]|群号|押金|转账|扫码|二维码|保证金|先付|(?:\d[\s._-]*){5}/i.test(
    text.normalize('NFKC').replace(/[\s\u200b]/g, ''),
  )
}
export function teamError(e: unknown) {
  const messages: Record<string, string> = {
    TEAM_FULL: '名额已满，成员退出后可继续审批。',
    ALREADY_MEMBER: '你已经是正式成员。',
    APPLICATION_PENDING: '你已有待审批申请。',
    DEADLINE_PASSED: '已过截止时间，请核对北京时间。',
    UNSAFE_CONTENT: '请移除联系方式、链接或交易引导。',
    STALE_VERSION: '此内容已经更新。请重新加载后再操作。',
    KEY_REUSED: '请求内容不一致，请刷新页面。',
  }
  if (e instanceof ApiFailure && e.code && Object.hasOwn(messages, e.code))
    return messages[e.code] ?? explain(e)
  return explain(e)
}
export function useList<T>(path: () => ApiPath | null, live = false) {
  const rows = shallowRef<T[]>([]),
    more = ref(false),
    loading = ref(true),
    problem = ref('')
  let active: AbortController | undefined, timer: ReturnType<typeof setTimeout> | undefined
  function cancel() {
    active?.abort()
    clearTimeout(timer)
  }
  async function load() {
    cancel()
    const url = path()
    problem.value = ''
    more.value = false
    rows.value = []
    if (!url) {
      loading.value = false
      return
    }
    const { signal } = (active = new AbortController())
    loading.value = true
    try {
      const page = (await readData(url, { signal, withMeta: true })) as Page<T>
      if (signal.aborted) return
      if (!Array.isArray(page?.data) || typeof page.meta?.has_more !== 'boolean')
        throw new ApiFailure(502)
      rows.value = page.data
      more.value = page.meta.has_more
      if (live) {
        const delays = (page.data as Team[])
          .map((t) => Date.parse(t.deadline) - Date.parse(page.meta.as_of))
          .filter((v) => v > 0)
        if (delays.length) timer = setTimeout(load, Math.min(2000000000, Math.min(...delays) + 100))
      }
    } catch (e) {
      if (!signal.aborted) problem.value = teamError(e)
    } finally {
      if (!signal.aborted) loading.value = false
    }
  }
  watch(path, () => void load(), { immediate: true })
  onUnmounted(cancel)
  return { rows, more, loading, problem, load }
}

export function useTeamWrite() {
  const account = useAccount(),
    busy = ref(false),
    problem = ref(''),
    message = ref('')
  // Keep the same request key on network retries. Neither text nor keys go into web storage.
  let previous = '',
    key = ''
  async function save(
    path: ApiPath,
    body: object = {},
    method: 'POST' | 'PATCH' | 'DELETE' | 'PUT' = 'POST',
    deduplicate = false,
  ) {
    if (busy.value) return
    problem.value = ''
    message.value = ''
    if (!account.profile) {
      problem.value = '请先登录。'
      return
    }
    busy.value = true
    try {
      const signature = JSON.stringify([path, body])
      if (deduplicate && signature !== previous) {
        key = crypto.randomUUID()
        previous = signature
      }
      const id = await readData(path, {
        method,
        body,
        csrf: account.profile.csrf_token,
        key: deduplicate ? key : undefined,
      })
      if (typeof id !== 'string') throw new ApiFailure(502)
      previous = ''
      key = ''
      return id
    } catch (e) {
      problem.value = teamError(e)
    } finally {
      busy.value = false
    }
  }
  return { save, busy, problem, message }
}
