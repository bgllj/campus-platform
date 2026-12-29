<script setup lang="ts">
import { ref, watch, onUnmounted } from 'vue'
import { MessageSquarePlus, Inbox, RefreshCw, Clock3 } from '@lucide/vue'
import { readData } from '@/lib/api'
import { operationError, useWrite } from '@/lib/collection'
import { topics, type Topic } from '@/lib/governance'
import { beijing } from '@/lib/club'
import SwipeDeck from '@/components/SwipeDeck.vue'
import Pager from '@/components/teams/TeamPager.vue'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
type Receipt = {
  id: string
  topic: Topic
  assigned: boolean
  outcome: string | null
  created_at: string
}
type Progress = { items: Receipt[]; has_more: boolean; muted_until: string | null }
const page = ref(1),
  info = ref<Progress>(),
  issue = ref(''),
  editing = ref(false),
  note = ref('')
const { save, busy, problem, message } = useWrite()
let active: AbortController | undefined
async function load() {
  active?.abort()
  active = new AbortController()
  const { signal } = active
  issue.value = ''
  info.value = undefined
  try {
    const data = (await readData(`/api/v1/me/feedback?page=${page.value}`, { signal })) as Progress
    if (!signal.aborted) info.value = data
  } catch (e) {
    if (!signal.aborted) issue.value = operationError(e)
  }
}
watch(page, load, { immediate: true })
onUnmounted(() => active?.abort())
function toggle() {
  editing.value = !editing.value
  problem.value = ''
  message.value = ''
}
async function submit() {
  if (await save('/api/v1/feedback', { explanation: note.value.trim() }, 'POST', true)) {
    note.value = ''
    editing.value = false
    message.value = '已收到反馈，可在这里查看处理结果。'
    if (page.value === 1) await load()
    else page.value = 1
  }
}
</script>
<template>
  <div class="wrap max-w-3xl py-3 sm:py-10">
    <TeamLinks />
    <div class="flex items-center gap-2 justify-between mt-3 mb-5">
      <h1 class="flex items-center gap-2 text-2xl sm:text-4xl">
        <Inbox class="text-action size-7 max-sm:hidden" aria-hidden="true" />我的举报
      </h1>
      <Button
        class="rounded-full max-sm:text-sm max-sm:px-3"
        @click="toggle"
        :disabled="busy"
        :aria-expanded="editing"
        ><MessageSquarePlus class="size-4" aria-hidden="true" />{{
          editing ? '返回记录' : '反馈异常'
        }}</Button
      >
    </div>
    <p v-if="info?.muted_until" class="sheet p-4 mb-4 text-sm">
      账号禁言至 {{ beijing(info.muted_until) }}。如有异议，请通过“反馈异常”申请复核。
    </p>
    <FeedbackNote :message="message" :problem="problem" />
    <form v-if="editing" @submit.prevent="submit" class="sheet editor-box grid gap-4">
      <label class="editor-field"
        >问题说明<textarea
          class="editor-control"
          rows="4"
          required
          maxlength="300"
          v-model="note"
          placeholder="描述出现问题的页面和操作，或说明申请复核的原因。"
        />
      </label>
      <p class="text-sm text-muted">
        请勿填写联系方式、密码或群聊原文。举报内容和账号，请使用对应招募、评论或群消息旁的举报按钮。
      </p>
      <Button :disabled="!note.trim() || busy" type="submit">提交反馈</Button>
    </form>
    <template v-else>
      <div class="flex gap-4 text-sm mb-3 items-center">
        <strong>处理进度</strong
        ><RouterLink class="text-action min-h-11 inline-flex items-center" to="/me/tool-feedback"
          >工具失效反馈 →</RouterLink
        >
        <Button size="sm" variant="ghost" class="ml-auto" aria-label="刷新记录" @click="load"
          ><RefreshCw class="size-4" aria-hidden="true"
        /></Button>
      </div>
      <StatePanel v-if="issue" kind="error" :title="issue" :retry="load" />
      <StatePanel v-else-if="!info" kind="loading" title="正在查询进度…" />
      <StatePanel
        v-else-if="!info.items.length"
        kind="empty"
        title="暂无举报记录"
        description="提交举报或异常反馈后，处理结果会显示在这里。"
      />
      <SwipeDeck v-else label="举报记录">
        <article
          v-for="item in info.items"
          :key="item.id"
          data-slide=""
          class="sheet editor-box mb-4 grid gap-4 wrap-anywhere"
        >
          <div class="flex items-center justify-between gap-3">
            <h2 class="text-lg">{{ topics[item.topic] }}</h2>
            <span class="badge">{{
              item.outcome ? '已结案' : item.assigned ? '核查中' : '等待处理'
            }}</span>
          </div>
          <p class="inline-flex items-center gap-2 text-muted text-sm">
            <Clock3 class="size-4" aria-hidden="true" />{{ beijing(item.created_at) }}
          </p>
          <p v-if="item.outcome">{{ item.outcome }}</p>
          <p class="text-sm text-muted">编号 · {{ item.id }}</p>
        </article>
      </SwipeDeck>
      <Pager v-if="info" v-model="page" :more="info.has_more" />
    </template>
  </div>
</template>
