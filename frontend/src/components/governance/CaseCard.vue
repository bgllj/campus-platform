<script setup lang="ts">
import { computed, ref } from 'vue'
import { CircleUserRound, LockKeyhole } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { useWrite } from '@/lib/collection'
import { beijing } from '@/lib/club'
import { topics, chatKinds, type Ticket } from '@/lib/governance'
import EvidencePanel from './EvidencePanel.vue'
const props = defineProps<{ item: Ticket }>()
const emit = defineEmits<{ done: [message: string] }>()
const { save, busy, problem } = useWrite()
const base = `/api/v1/admin/reports/${props.item.id}` as const
const reason = ref(''),
  reviewed = ref(false),
  sanction = ref(''),
  minutes = ref(60),
  purpose = ref('')
const canAct = computed(
  () => props.item.current && (props.item.topic !== 'message' || reviewed.value),
)
const removable = computed(
  () => canAct.value && ['message', 'comment', 'recruitment'].includes(props.item.topic),
)
async function assign(action: 'claim' | 'release') {
  if (await save(`${base}/assign`, { action, version: props.item.version }))
    emit('done', action === 'claim' ? '已领取，请核实后处理。' : '已交回待办队列。')
}
async function review() {
  if (await save(`${base}/review`, { version: props.item.version, purpose: purpose.value }))
    emit('done', '已记录复核，30 天内可继续核查。')
}
async function finish(remove: boolean) {
  if (!reason.value.trim()) {
    problem.value = '请填写处理理由。'
    return
  }
  const penalty = sanction.value
  if (
    (remove || penalty) &&
    !confirm(
      [
        '确认',
        remove ? '下架内容并' : '',
        penalty === 'mute'
          ? `禁言 ${minutes.value} 分钟并`
          : penalty === 'ban'
            ? '封禁账号、撤销全部登录会话并'
            : '',
        '结案？',
      ].join(''),
    )
  )
    return
  if (
    await save(`${base}/resolution`, {
      version: props.item.version,
      action: remove ? 'remove' : penalty || props.item.topic === 'other' ? 'resolve' : 'dismiss',
      reason: reason.value.trim(),
      sanction: penalty || undefined,
      minutes: penalty === 'mute' ? minutes.value : undefined,
    })
  )
    emit('done', '处理结果已保存并记录审计。')
}
</script>
<template>
  <article class="sheet editor-box grid gap-3 wrap-anywhere">
    <div class="flex items-center justify-between gap-3">
      <h2 class="text-lg">{{ topics[item.topic] }}</h2>
      <span class="badge">{{ item.overdue ? '待复核' : item.mine ? '我在处理' : '待领取' }}</span>
    </div>
    <p class="text-sm text-muted">{{ beijing(item.created_at) }} · {{ item.id.slice(0, 8) }}</p>
    <template v-if="!item.mine">
      <p class="flex items-center gap-2 text-sm text-muted">
        <LockKeyhole aria-hidden="true" class="size-4" />领取后查看案件信息
      </p>
      <Button :disabled="busy" @click="assign('claim')">领取案件</Button>
    </template>
    <template v-else>
      <p v-if="item.subject" class="flex gap-2 items-center">
        <CircleUserRound class="size-5 text-muted shrink-0" aria-hidden="true" />涉及账号 ·
        {{ item.subject }}
      </p>
      <p>
        问题 · {{ item.topic === 'message' ? chatKinds[item.explanation ?? ''] : item.explanation }}
      </p>
      <p v-if="item.excerpt" class="rounded-xl bg-paper p-4 whitespace-pre-wrap">
        {{ item.excerpt }}
      </p>
      <p v-if="!item.current && item.topic !== 'other'" class="text-sm text-muted">
        原内容已更新或不可见，仅可记录核查结果。
      </p>
      <template v-if="item.overdue">
        <label class="editor-field"
          >复核理由<select class="editor-control" v-model="purpose">
            <option value="">查阅已暂停，请选择延期理由</option>
            <option value="pending">仍需核验原消息</option>
            <option value="appeal">申诉复核</option>
          </select></label
        >
        <Button variant="outline" :disabled="!purpose || busy" @click="review"
          >记录复核并延长 30 天</Button
        >
      </template>
      <EvidencePanel
        v-else-if="item.topic === 'message'"
        :item="item"
        @reviewed="reviewed = true"
      />
      <label class="editor-field"
        >处理理由<textarea
          rows="2"
          maxlength="300"
          class="editor-control"
          v-model="reason"
          placeholder="将告知反馈人，请勿填写证据原文或个人信息。"
        />
      </label>
      <div v-if="canAct && item.punishable" class="flex gap-3 flex-wrap">
        <label class="editor-field flex-1 min-w-36"
          >账号处置<select v-model="sanction" class="editor-control">
            <option value="">不处罚</option>
            <option value="mute">限时禁言</option>
            <option value="ban">封禁并撤销登录</option>
          </select></label
        >
        <label v-if="sanction === 'mute'" class="editor-field flex-1 min-w-28"
          >禁言时长<select class="editor-control" v-model="minutes">
            <option :value="60">1 小时</option>
            <option :value="1440">1 天</option>
            <option :value="10080">7 天</option>
          </select></label
        >
      </div>
      <div class="flex gap-2 flex-wrap">
        <Button v-if="removable" @click="finish(true)" :disabled="busy">下架并结案</Button>
        <Button
          :variant="removable ? 'outline' : 'default'"
          @click="finish(false)"
          :disabled="busy"
          >{{ sanction ? '处罚并结案' : removable ? '不予下架并结案' : '记录结果并结案' }}</Button
        >
        <Button variant="ghost" @click="assign('release')" :disabled="busy">交回案件</Button>
      </div>
    </template>
    <FeedbackNote :problem="problem" />
  </article>
</template>
