<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue'
import {
  ArrowLeft,
  UsersRound,
  Megaphone,
  Send,
  Reply,
  Flag,
  ChevronDown,
  X,
  MessagesSquare,
  RefreshCw,
} from '@lucide/vue'
import { useChat, type Room, type Entry } from '@/lib/chat'
import { useAccount } from '@/lib/account'
import { beijing } from '@/lib/club'
import { risky, warning } from '@/lib/teams'
import RoomTools from './RoomTools.vue'
import { Button } from '@/components/ui/button'
const props = defineProps<{ room: Room }>()
const chat = useChat(),
  account = useAccount()
const log = ref<HTMLElement>(),
  box = ref<HTMLTextAreaElement>(),
  tools = ref<InstanceType<typeof RoomTools>>()
const draft = ref(''),
  quote = ref<Entry>(),
  bottom = ref(true)
const unsafe = computed(() => risky(draft.value))
const connected = computed(() => chat.status === 'ready' && chat.subscribed)
const muted = computed(() => !!props.room.muted_until)
let alarm: ReturnType<typeof setTimeout> | undefined
watch(
  () => props.room.muted_until,
  (until) => {
    clearTimeout(alarm)
    if (until)
      alarm = setTimeout(
        () => void chat.refresh(),
        Math.max(1000, Date.parse(until) - Date.now() + 200),
      )
  },
  { immediate: true },
)
function scroll() {
  const el = log.value
  if (!el) return
  bottom.value = el.scrollHeight - el.scrollTop - el.clientHeight < 35
  if (bottom.value) chat.markRead()
}
async function latest() {
  await nextTick()
  if (log.value) log.value.scrollTop = log.value.scrollHeight
  scroll()
}
async function previous() {
  const el = log.value
  if (!el) return
  const before = el.scrollHeight,
    top = el.scrollTop
  await chat.older()
  await nextTick()
  el.scrollTop = top + el.scrollHeight - before
}
function reply(m: Entry) {
  quote.value = m
  box.value?.focus()
  if (bottom.value) void latest()
}
function edit(body: string, id: string) {
  draft.value = body
  chat.clearDraft(id)
  box.value?.focus()
}
function submit() {
  const text = draft.value.trim()
  if (!text || unsafe.value || muted.value || !connected.value) return
  if (chat.send(text, quote.value?.seq ?? null)) {
    draft.value = ''
    quote.value = undefined
    void latest()
    box.value?.focus()
  }
}
function key(e: KeyboardEvent) {
  if (
    e.key === 'Enter' &&
    !e.shiftKey &&
    !e.isComposing &&
    e.keyCode !== 229 &&
    matchMedia('(pointer:fine)').matches
  ) {
    e.preventDefault()
    submit()
  }
}
function visibility() {
  if (!document.hidden) {
    scroll()
    void chat.refresh()
  }
}
watch(
  () => chat.rows.at(-1)?.seq,
  () => {
    if (bottom.value) void latest()
  },
)
watch(
  () => chat.subscribed,
  (active) => {
    if (active && bottom.value) void latest()
  },
)
watch(
  () => chat.pending.length,
  () => {
    if (bottom.value) void latest()
  },
)
onMounted(() => {
  document.addEventListener('visibilitychange', visibility)
  void latest()
})
onUnmounted(() => {
  clearTimeout(alarm)
  document.removeEventListener('visibilitychange', visibility)
})
</script>
<template>
  <section class="conversation" aria-label="群聊窗口">
    <header class="heading">
      <RouterLink to="/messages" class="icon back" aria-label="返回群聊列表"
        ><ArrowLeft aria-hidden="true"
      /></RouterLink>
      <div class="grow min-w-0">
        <h2 class="truncate" :title="room.title">{{ room.title }}</h2>
        <p class="meta" role="status">
          <i :class="{ active: connected }"></i
          >{{
            connected ? '实时连接' : chat.status === 'disconnected' ? '正在重连…' : '正在同步…'
          }}
          · {{ room.member_count }} 人
        </p>
      </div>
      <button class="icon" aria-label="群公告" title="群公告" @click="tools?.show('announcement')">
        <Megaphone aria-hidden="true" />
      </button>
      <button
        class="icon"
        aria-label="查看队伍成员"
        title="队伍成员"
        @click="tools?.show('members')"
      >
        <UsersRound aria-hidden="true" />
      </button>
    </header>
    <button v-if="room.announcement" class="announcement" @click="tools?.show('announcement')">
      <strong>公告</strong><span class="truncate">{{ room.announcement }}</span
      ><ChevronDown class="ml-auto size-4 shrink-0" aria-hidden="true" />
    </button>
    <div
      ref="log"
      class="thread"
      role="log"
      aria-label="聊天记录"
      tabindex="0"
      @scroll.passive="scroll"
    >
      <div class="center">
        <button class="history" v-if="chat.more" :disabled="chat.paging" @click="previous">
          {{ chat.paging ? '加载中…' : '查看更早消息' }}
        </button>
        <span v-else-if="chat.syncing">正在同步聊天记录…</span>
        <span v-else>仅显示本次加入后的消息 · 保留 90 天</span>
      </div>
      <div v-if="!chat.rows.length && !chat.syncing && !chat.pending.length" class="start">
        <MessagesSquare aria-hidden="true" class="size-8 text-action" />
        <p>和队友打个招呼吧</p>
      </div>
      <article
        v-for="m in chat.rows"
        :key="m.seq"
        class="row"
        :class="{ own: m.author?.id === account.profile?.id }"
        :data-seq="m.seq"
      >
        <template v-if="m.author && m.body">
          <span aria-hidden="true" class="avatar">{{ Array.from(m.author.nickname)[0] }}</span>
          <div class="message">
            <div class="by">
              <strong>{{ m.author.nickname }}</strong><time :datetime="m.sent_at">{{
                beijing(m.sent_at).slice(5)
              }}</time>
            </div>
            <div class="bubble">
              <blockquote v-if="m.quote_seq">
                {{ m.quote ? m.quote.nickname + ' · ' + m.quote.body : '引用消息已不可用' }}
              </blockquote>
              <p>{{ m.body }}</p>
            </div>
            <div class="actions">
              <button @click="reply(m)" :aria-label="'引用第 ' + m.seq + ' 条消息'">
                <Reply aria-hidden="true" />引用
              </button>
              <button
                v-if="m.author.id !== account.profile?.id"
                @click="tools?.show('report', m.seq)"
                :aria-label="'举报第 ' + m.seq + ' 条消息'"
              >
                <Flag aria-hidden="true" />举报
              </button>
            </div>
          </div>
        </template>
        <p v-else class="center w-full">消息已隐藏</p>
      </article>
      <article class="pending" v-for="m in chat.pending" :key="m.client_id">
        <p>{{ m.body }}</p>
        <span role="status">{{ m.failed || '发送中…' }}</span>
        <template v-if="m.failed">
          <button @click="chat.retrySend(m)" :disabled="!connected || muted">
            <RefreshCw class="size-4" aria-hidden="true" />重试
          </button>
          <button @click="edit(m.body, m.client_id)">重新编辑</button>
        </template>
      </article>
    </div>
    <div class="dock">
      <button v-if="!bottom" class="jump" @click="latest">
        <ChevronDown aria-hidden="true" class="size-4" />{{
          room.unread ? room.unread + ' 条新消息' : '回到最新'
        }}
      </button>
      <p v-if="chat.conversationError" class="error" role="alert">
        {{ chat.conversationError }} <button class="text-action" @click="chat.sync()">重试</button>
      </p>
      <p v-if="muted && room.muted_until" class="muted" role="status">
        已禁言至 {{ beijing(room.muted_until) }}（北京时间）
      </p>
      <form v-else @submit.prevent="submit">
        <div v-if="quote" class="quote">
          <Reply class="size-4 shrink-0" aria-hidden="true" /><span class="truncate"
            >{{ quote.author?.nickname }} · {{ quote.body }}</span
          ><button
            type="button"
            class="icon ml-auto"
            aria-label="取消引用"
            @click="quote = undefined"
          >
            <X aria-hidden="true" />
          </button>
        </div>
        <div class="compose">
          <textarea
            ref="box"
            aria-label="群消息"
            rows="2"
            maxlength="1000"
            placeholder="发送消息给队友…"
            v-model="draft"
            @keydown="key"
          />
          <Button
            type="submit"
            class="send"
            :disabled="!connected || !draft.trim() || unsafe || chat.pending.length >= 12"
            ><Send aria-hidden="true" />发送</Button
          >
        </div>
        <p role="alert" v-if="unsafe" class="error">{{ warning }}</p>
        <div class="hint" v-else>
          <span>请在站内交流，切勿转账或支付押金。</span><span>{{ draft.length }} / 1000</span>
        </div>
      </form>
    </div>
    <RoomTools ref="tools" :room="room" />
  </section>
</template>
<style scoped>
.conversation {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.heading,
.announcement,
.meta,
.by,
.actions,
.actions button,
.pending button,
.compose,
.hint,
.quote,
.jump {
  display: flex;
  align-items: center;
}
.heading {
  padding: 14px 20px;
  border-bottom: 1px solid var(--color-line);
}
.heading h2 {
  font-size: 19px;
}
.meta {
  gap: 6px;
  color: var(--color-muted);
  font-size: 13px;
  margin-top: 3px;
}
.meta i {
  height: 7px;
  width: 7px;
  border-radius: 50%;
  background: #c49034;
}
.meta i.active {
  background: #00825d;
}
.icon {
  display: inline-grid;
  place-items: center;
  min-height: 44px;
  min-width: 44px;
  border-radius: 14px;
  color: #434f69;
}
.icon:hover {
  background: var(--color-accent);
  color: var(--color-action);
}
.icon svg {
  width: 20px;
  height: 20px;
}
.back {
  display: none;
}
.announcement {
  min-height: 44px;
  gap: 12px;
  padding: 8px 24px;
  text-align: left;
  background: #edf3ff;
  font-size: 14px;
  color: var(--color-action);
}
.announcement strong {
  flex: none;
}
.thread {
  position: relative;
  flex: 1;
  overflow: auto;
  overscroll-behavior: contain;
  overflow-anchor: none;
  background: linear-gradient(155deg, #f9fbff, #f4f6fb);
  padding: 16px 24px 4px;
  scrollbar-width: thin;
}
.thread:focus-visible {
  outline-offset: -3px;
}
.center,
.start,
.hint,
.by,
.actions,
.pending,
.quote,
.muted {
  color: var(--color-muted);
  font-size: 13px;
}
.center {
  text-align: center;
  margin: 0 auto 18px;
}
.history {
  min-height: 44px;
  color: var(--color-action);
}
.start {
  display: grid;
  place-items: center;
  gap: 12px;
  position: absolute;
  inset: 30% 0 auto;
  font-size: 15px;
}
.row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin-bottom: 12px;
}
.avatar {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  color: var(--color-action);
  background: #dce7ff;
  font-weight: 650;
}
.own,
.own .by,
.own .actions {
  flex-direction: row-reverse;
}
.own .avatar {
  background: #132143;
  color: white;
}
.message {
  max-width: min(82%, 540px);
  display: flex;
  align-items: flex-start;
  flex-direction: column;
}
.own .message {
  align-items: flex-end;
}
.by {
  gap: 10px;
  overflow-wrap: anywhere;
  flex-wrap: wrap;
}
.by strong {
  color: #39455f;
}
.by time {
  font-size: 12px;
}
.bubble,
.pending p {
  border-radius: 4px 16px 16px;
  padding: 10px 15px;
  max-width: 100%;
  margin-top: 5px;
  line-height: 1.55;
  color: var(--color-ink);
  background: white;
  box-shadow: 0 2px 6px #2134520c;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
.own .bubble {
  color: white;
  background: var(--color-primary);
  border-radius: 16px 4px 16px 16px;
}
.bubble blockquote {
  border-left: 2px solid currentColor;
  padding-left: 9px;
  margin-bottom: 6px;
  font-size: 14px;
}
.actions,
.actions button,
.pending button,
.jump {
  gap: 5px;
}
.actions button,
.pending button {
  min-height: 36px;
  padding: 0 6px;
}
.actions svg {
  width: 14px;
  height: 14px;
}
.actions button:hover {
  color: var(--color-action);
}
.pending {
  text-align: right;
}
.pending p {
  font-size: 15px;
  width: fit-content;
  margin-left: auto;
  border: 1px dashed var(--color-input);
}
.pending button {
  display: inline-flex;
  color: var(--color-action);
}
.dock {
  position: relative;
  border-top: 1px solid var(--color-line);
  padding: 14px 20px 10px;
}
.compose {
  align-items: flex-end;
  gap: 12px;
}
.compose textarea {
  flex: 1;
  min-width: 0;
  line-height: 1.5;
  resize: none;
  outline-offset: 2px;
  padding: 5px 8px;
}
.hint {
  justify-content: space-between;
  margin-top: 6px;
  gap: 6px;
  font-size: 12px;
}
.hint span:last-child {
  white-space: nowrap;
}
.error {
  font-size: 14px;
  color: var(--color-destructive);
}
.quote {
  gap: 6px;
  padding-left: 10px;
  background: var(--color-paper);
  border-left: 2px solid var(--color-primary);
  margin-bottom: 6px;
}
.jump {
  position: absolute;
  z-index: 1;
  top: -50px;
  left: 50%;
  transform: translateX(-50%);
  padding: 8px 16px;
  border: 1px solid var(--color-line);
  background: #fff;
  color: var(--color-action);
  font-size: 14px;
  border-radius: 24px;
  box-shadow: 0 5px 22px #12214312;
}
@media (max-width: 800px) {
  .back {
    display: grid;
    margin-left: -9px;
  }
  .heading {
    padding: 9px 10px 9px 14px;
  }
  .heading h2 {
    font-size: 17px;
  }
  .thread {
    padding: 12px 14px 4px;
  }
  .dock {
    padding: 10px 14px;
  }
  .send {
    padding-inline: 13px;
    font-size: 14px;
  }
  .row {
    gap: 8px;
    margin-bottom: 4px;
  }
  .actions button,
  .pending button {
    min-height: 44px;
  }
  .bubble {
    font-size: 15px;
    padding: 9px 12px;
  }
  .announcement {
    padding: 7px 15px;
  }
  .hint {
    font-size: 12px;
  }
}
</style>
