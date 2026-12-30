import { computed, ref, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import { ApiFailure, readData, explain } from './api'
import { useAccount } from './account'

export type Room = {
  id: string
  team_id: string
  membership_id: string
  title: string
  captain: boolean
  member_count: number
  version: number
  announcement: string | null
  announcement_version: number
  join_seq: string
  last_read_seq: string
  last_seq: string
  unread: number
  muted_until: string | null
}
export type Entry = {
  seq: string
  body: string | null
  author: { id: string; nickname: string } | null
  client_id: string | null
  quote_seq: string | null
  quote: { nickname: string; body: string } | null
  sent_at: string
}
type History = { items: Entry[]; more: boolean; membership_id: string; high: string }
type Frame = {
  type: string
  room_id?: string
  request_id?: string
  client_id?: string
  code?: string
  seq?: string
  data?: Entry
}
type Draft = {
  client_id: string
  body: string
  quote_seq: string | null
  failed: string
  request: string
}
const errors: Record<string, string> = {
  MUTED: '你已被禁言，暂时无法发送。',
  CONTENT_BLOCKED: '请移除联系方式、外链或转账引导。',
  INVALID_QUOTE: '引用的消息已不可用，请取消引用。',
  RATE_LIMITED: '发送太快，请稍后重试。',
  KEY_REUSED: '消息内容已改变，请重新编辑。',
}
export function mergeRows(rows: Entry[], next: Entry[]) {
  const unique = new Map(rows.map((m) => [m.seq, m]))
  for (const row of next) unique.set(row.seq, row)
  return [...unique.values()].sort((a, b) =>
    BigInt(a.seq) < BigInt(b.seq) ? -1 : BigInt(a.seq) > BigInt(b.seq) ? 1 : 0,
  )
}
export const useChat = defineStore('chat', () => {
  const account = useAccount()
  const rooms = ref<Room[]>([]),
    notifications = ref(0),
    selected = ref('')
  const room = computed(() => rooms.value.find((r) => r.id === selected.value))
  const unread = computed(() => rooms.value.reduce((sum, r) => sum + r.unread, 0))
  const rows = shallowRef<Entry[]>([]),
    pending = ref<Draft[]>([])
  const status = ref<'connecting' | 'ready' | 'disconnected'>('connecting')
  const loading = ref(true),
    syncing = ref(false),
    more = ref(false),
    paging = ref(false)
  const problem = ref(''),
    conversationError = ref(''),
    revoked = ref(''),
    subscribed = ref(false),
    revision = ref(0)
  let ws: WebSocket | undefined,
    retry = 0,
    generation = 0,
    listing = 0,
    high = '',
    subscribeId = '',
    readAt = ''
  let reconnect: ReturnType<typeof setTimeout> | undefined,
    debounce: ReturnType<typeof setTimeout> | undefined
  let watchdog: ReturnType<typeof setTimeout> | undefined
  const timers = new Map<string, ReturnType<typeof setTimeout>>()
  function command(type: string, fields: object = {}) {
    if (!ws || ws.readyState !== WebSocket.OPEN) return ''
    const request_id = crypto.randomUUID()
    ws.send(JSON.stringify({ type, request_id, ...fields }))
    return request_id
  }
  function clearDraft(id: string) {
    clearTimeout(timers.get(id))
    timers.delete(id)
    pending.value = pending.value.filter((d) => d.client_id !== id)
  }
  function reset() {
    generation++
    for (const timer of timers.values()) clearTimeout(timer)
    timers.clear()
    rows.value = []
    pending.value = []
    selected.value = ''
    more.value = false
    paging.value = false
    syncing.value = false
    high = ''
    readAt = ''
    subscribeId = ''
    subscribed.value = false
    conversationError.value = ''
  }
  function leave() {
    if (selected.value) command('room.unsubscribe', { room_id: selected.value })
    reset()
  }
  function revoke(id: string) {
    listing++
    rooms.value = rooms.value.filter((r) => r.id !== id)
    if (selected.value === id) {
      reset()
      revoked.value = '你已不在该队伍中，群聊访问权限已收回。'
    }
    schedule()
  }
  async function refresh() {
    if (!account.profile) return
    const token = ++listing
    try {
      const index = (await readData('/api/v1/rooms')) as { rooms: Room[]; notifications: number }
      if (token !== listing) return
      if (!Array.isArray(index?.rooms)) throw new ApiFailure(502)
      const old = room.value
      if (
        old &&
        !index.rooms.some((r) => r.id === old.id && r.membership_id === old.membership_id)
      ) {
        reset()
        revoked.value = '成员身份已变更，请重新选择队伍。'
      }
      // HTTP owns membership and metadata. A socket can advance a room after the
      // snapshot was taken, even if the user has since switched rooms.
      const live = new Map(rooms.value.map((r) => [r.id, r]))
      for (const next of index.rooms) {
        const current = live.get(next.id)
        if (!current || current.membership_id !== next.membership_id) continue
        if (BigInt(next.last_seq) < BigInt(current.last_seq)) {
          // A concurrent read on another device needs a fresh server count.
          if (next.last_read_seq !== current.last_read_seq) schedule()
          next.last_seq = current.last_seq
          next.unread = current.unread
        }
        if (next.id === selected.value && readAt && BigInt(next.last_seq) <= BigInt(readAt))
          next.unread = 0
      }
      rooms.value = index.rooms
      notifications.value = index.notifications
      problem.value = ''
    } catch (e) {
      if (token !== listing) return
      if (e instanceof ApiFailure && [401, 403].includes(e.status)) {
        stop()
        window.dispatchEvent(new Event('session-revoked'))
        return
      }
      problem.value = explain(e)
    } finally {
      if (token === listing) loading.value = false
    }
  }
  function schedule() {
    if (debounce) return
    debounce = setTimeout(() => {
      debounce = undefined
      void refresh()
    }, 100)
  }
  async function page(r: Room, query = '') {
    return (await readData(
      `/api/v1/rooms/${r.id}/messages?membership_id=${r.membership_id}${query}`,
    )) as History
  }
  function add(entries: Entry[]) {
    for (const m of entries) if (m.client_id) clearDraft(m.client_id)
    rows.value = mergeRows(rows.value, entries)
  }
  function subscribe() {
    if (status.value === 'ready' && room.value && high && !syncing.value) {
      subscribeId = command('room.subscribe', {
        room_id: selected.value,
        membership_id: room.value.membership_id,
        after_seq: high,
      })
    }
  }
  function failure(e: unknown, r: Room) {
    if (e instanceof ApiFailure && [401, 403, 404].includes(e.status)) revoke(r.id)
    else conversationError.value = explain(e)
  }
  async function sync() {
    const r = room.value
    if (!r) return
    const token = ++generation
    syncing.value = true
    subscribed.value = false
    paging.value = false
    conversationError.value = ''
    try {
      let cursor = high
      for (;;) {
        const result = await page(r, cursor ? '&after_seq=' + cursor : '')
        if (token !== generation) return
        if (result.membership_id !== r.membership_id) {
          revoke(r.id)
          return
        }
        add(result.items)
        if (!cursor) more.value = result.more
        if (!cursor || !result.more) {
          high = result.high
          break
        }
        const end = result.items.at(-1)?.seq
        if (!end || end === cursor) throw new ApiFailure(502)
        cursor = end
      }
      syncing.value = false
      subscribe()
    } catch (e) {
      if (token === generation) {
        syncing.value = false
        failure(e, r)
      }
    }
  }
  function open(r: Room) {
    if (selected.value === r.id) return
    leave()
    revoked.value = ''
    selected.value = r.id
    readAt = r.last_read_seq
    void sync()
  }
  async function older() {
    const r = room.value,
      first = rows.value[0]
    if (!r || !first || !more.value || syncing.value || paging.value) return
    const token = generation
    paging.value = true
    try {
      const result = await page(r, '&before_seq=' + first.seq)
      if (token !== generation) return
      if (result.membership_id !== r.membership_id) {
        revoke(r.id)
        return
      }
      add(result.items)
      more.value = result.more
    } catch (e) {
      if (token === generation) failure(e, r)
    } finally {
      if (token === generation) paging.value = false
    }
  }
  function markRead() {
    if (
      !subscribed.value ||
      !room.value ||
      !high ||
      document.hidden ||
      BigInt(high) <= BigInt(readAt || 0)
    )
      return
    if (command('room.read', { room_id: selected.value, seq: high })) {
      readAt = high
      if (BigInt(high) >= BigInt(room.value.last_seq)) room.value.unread = 0
    }
  }
  function retrySend(d: Draft) {
    const request = subscribed.value
      ? command('message.send', {
          room_id: selected.value,
          client_id: d.client_id,
          data: { body: d.body, quote_seq: d.quote_seq },
        })
      : ''
    d.request = request
    d.failed = request ? '' : '等待连接恢复后重试。'
    clearTimeout(timers.get(d.client_id))
    if (request)
      timers.set(
        d.client_id,
        setTimeout(() => {
          if (!d.failed) {
            d.failed = '未收到确认，请重试。'
            void sync()
          }
        }, 10000),
      )
  }
  function send(body: string, quote_seq: string | null) {
    if (!subscribed.value || pending.value.length >= 12) return false
    pending.value.push({ body, quote_seq, client_id: crypto.randomUUID(), request: '', failed: '' })
    retrySend(pending.value[pending.value.length - 1]!)
    return true
  }
  function receive(m: Frame) {
    if (m.type === 'hello') {
      command('auth', { csrf_token: account.profile?.csrf_token })
      return
    }
    if (m.type === 'ready') {
      status.value = 'ready'
      retry = 0
      void refresh().then(() => {
        if (!syncing.value) subscribe()
      })
      return
    }
    if (m.type === 'session.revoked') {
      stop()
      window.dispatchEvent(new Event('session-revoked'))
      return
    }
    if (m.type === 'room.revoked' && m.room_id) {
      revoke(m.room_id)
      return
    }
    if (
      m.type === 'room.updated' ||
      m.type === 'notification.created' ||
      m.type === 'room.unread'
    ) {
      if (m.type !== 'room.unread') revision.value++
      schedule()
      return
    }
    if (!selected.value || (m.room_id && m.room_id !== selected.value)) return
    if (m.type === 'error') {
      const draft = pending.value.find((d) => d.request === m.request_id)
      if (m.code === 'NOT_MEMBER') {
        revoke(selected.value)
        return
      }
      if (draft) draft.failed = errors[m.code ?? ''] ?? '发送失败，请重试。'
      else if (m.request_id === subscribeId) conversationError.value = '无法连接该群，请重试。'
    }
    if (m.type === 'ack' && m.request_id === subscribeId) subscribed.value = true
    if (m.type === 'ack' && m.client_id && m.seq && high && BigInt(m.seq) <= BigInt(high))
      clearDraft(m.client_id)
    if (m.type === 'sync.required' || m.type === 'message.hidden') {
      if (m.type === 'message.hidden') {
        rows.value = []
        high = ''
      }
      void sync()
    }
    if (m.type === 'message.created' && m.data && high && !syncing.value) {
      const seq = BigInt(m.data.seq)
      if (seq > BigInt(high) + 1n) {
        void sync()
        return
      }
      if (seq <= BigInt(high)) return
      high = m.data.seq
      add([m.data])
      // The inverse race is possible too: the list may already count this frame.
      const current = room.value
      if (current && seq > BigInt(current.last_seq)) {
        current.last_seq = m.data.seq
        if (m.data.author && m.data.author.id !== account.profile?.id) current.unread++
      }
    }
  }
  function connect() {
    if (!account.profile || ws) return
    clearTimeout(reconnect)
    status.value = 'connecting'
    const socket = new WebSocket(
      (location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/api/v1/ws',
      'campus.v1',
    )
    ws = socket
    function deadline(ms: number) {
      clearTimeout(watchdog)
      watchdog = setTimeout(() => socket.close(), ms)
    }
    deadline(10000)
    socket.onmessage = (event) => {
      if (ws !== socket) return
      deadline(65000)
      try {
        receive(JSON.parse(event.data) as Frame)
      } catch {
        socket.close()
      }
    }
    socket.onclose = (event) => {
      if (ws !== socket) return
      ws = undefined
      clearTimeout(watchdog)
      status.value = 'disconnected'
      subscribed.value = false
      readAt = ''
      for (const d of pending.value) if (!d.failed) d.failed = '连接中断，请重试。'
      if (event.code === 4401 || event.code === 4403) {
        stop()
        window.dispatchEvent(new Event('session-revoked'))
        return
      }
      const delay = Math.min(30000, 1000 * 2 ** retry++) * (0.8 + Math.random() * 0.4)
      reconnect = setTimeout(connect, delay)
    }
  }
  function stop() {
    clearTimeout(reconnect)
    clearTimeout(debounce)
    clearTimeout(watchdog)
    debounce = undefined
    const previous = ws
    ws = undefined
    previous?.close()
    reset()
    listing++
    rooms.value = []
    notifications.value = 0
    revoked.value = ''
    problem.value = ''
    loading.value = true
    status.value = 'disconnected'
    retry = 0
  }
  function start() {
    stop()
    if (account.profile) {
      void refresh()
      connect()
    }
  }
  return {
    rooms,
    notifications,
    selected,
    room,
    unread,
    rows,
    pending,
    status,
    loading,
    more,
    paging,
    syncing,
    problem,
    conversationError,
    revoked,
    subscribed,
    revision,
    refresh,
    start,
    stop,
    connect,
    open,
    leave,
    older,
    markRead,
    sync,
    send,
    clearDraft,
    retrySend,
  }
})
