import { ref, shallowRef, watch, onUnmounted } from 'vue'
import { readData, explain, ApiFailure } from './api'
import { useAccount } from './account'
export type CatalogueModule = {
  code: string
  name: string
  description: string
  enabled: boolean
  position: number
  version: number
}
type ApiPath = `/api/v1/${string}`
type Page<T> = { data: T[]; meta: { has_more: boolean; as_of: string } }
export function operationError(e: unknown) {
  const messages: Record<string, string> = {
    MODULE_DISABLED: '这个组队模块已停用，暂时不能招募或加入。已有成员仍可使用群聊。',
    TOOL_MODULE_DISABLED: '这个工具模块已停用。请刷新分类并选择其他模块。',
    TOOL_MODULE_IN_USE: '仍有工具关联此模块，请先移至其他分类，或直接停用模块。',
    DUPLICATE_MODULE: '已有同名模块，请换个名称。',
    RIDE_LOCKED: '已有待审批申请或同行成员，不能更改路线、时间、出行方式和费用。',
    ACCOUNT_MUTED: '账号禁言中，请在“我的举报”查看期限或申请复核。',
    TEAM_FULL: '名额已满，成员退出后可继续审批。',
    ALREADY_MEMBER: '你已经是正式成员。',
    APPLICATION_PENDING: '你已有待审批申请。',
    DEADLINE_PASSED: '已过截止时间，请核对北京时间。',
    UNSAFE_CONTENT: '请移除联系方式、链接或交易引导。',
    STALE_VERSION: '此内容已经更新。请重新加载后再操作。',
    INVALID_TOOL_URL: '请填写公开的 HTTPS 工具原址，移除账号、密钥或访问凭据。',
    DUPLICATE_TOOL: '该链接已收录或已提交。请查看工具目录或我的投稿。',
    FEEDBACK_PENDING: '已有待处理的反馈，可在我的反馈查看进度。',
    RANK_TAKEN: '推荐位已占用。请先取消原工具的推荐，或换一个位置。',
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
        const delays = (page.data as { deadline: string }[])
          .map((t) => Date.parse(t.deadline) - Date.parse(page.meta.as_of))
          .filter((v) => v > 0)
        if (delays.length) timer = setTimeout(load, Math.min(2000000000, Math.min(...delays) + 100))
      }
    } catch (e) {
      if (!signal.aborted) problem.value = operationError(e)
    } finally {
      if (!signal.aborted) loading.value = false
    }
  }
  watch(path, () => void load(), { immediate: true })
  onUnmounted(cancel)
  return { rows, more, loading, problem, load }
}

export function useWrite() {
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
      problem.value = operationError(e)
    } finally {
      busy.value = false
    }
  }
  return { save, busy, problem, message }
}
