<script setup lang="ts">
import { ref } from 'vue'
import { X, UsersRound, Megaphone } from '@lucide/vue'
import { useChat, type Room } from '@/lib/chat'
import { beijing } from '@/lib/club'
import { readData, explain } from '@/lib/api'
import { useTeamWrite, warning, risky, type Member } from '@/lib/teams'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { Button } from '@/components/ui/button'
const props = defineProps<{ room: Room }>()
const chat = useChat()
const dialog = ref<HTMLDialogElement>(),
  members = ref<Member[]>([]),
  draft = ref(''),
  minutes = ref(60)
const version = ref(0),
  mode = ref<'announcement' | 'members' | 'report'>('members'),
  reportSeq = ref(''),
  kind = ref('fraud')
const { busy, problem, message, save } = useTeamWrite()
const loading = ref(false)
async function roster() {
  loading.value = true
  try {
    members.value = (await readData(`/api/v1/teams/${props.room.team_id}/members`)) as Member[]
  } catch (e) {
    problem.value = explain(e)
  } finally {
    loading.value = false
  }
}
function show(next: typeof mode.value, seq = '') {
  mode.value = next
  problem.value = ''
  message.value = ''
  draft.value = props.room.announcement ?? ''
  version.value = props.room.announcement_version
  reportSeq.value = seq
  kind.value = 'fraud'
  if (next === 'members') void roster()
  dialog.value?.showModal()
}
async function publish() {
  if (risky(draft.value)) {
    problem.value = warning
    return
  }
  if (
    await save(
      `/api/v1/rooms/${props.room.id}/announcement`,
      { body: draft.value.trim(), version: version.value },
      'PUT',
    )
  ) {
    await chat.refresh()
    dialog.value?.close()
  }
}
async function manage(m: Member, op: 'remove' | 'mute' | 'unmute') {
  if (
    !confirm(
      (op === 'remove'
        ? '移出队伍'
        : op === 'mute'
          ? '禁言 ' + minutes.value + ' 分钟'
          : '解除禁言') +
        ' · ' +
        m.nickname +
        '？',
    )
  )
    return
  const url = `/api/v1/teams/${props.room.team_id}/members/${m.id}` as const
  const done =
    op === 'remove'
      ? await save(url, {}, 'DELETE')
      : await save(
          `${url}/mute`,
          { minutes: op === 'unmute' ? 0 : minutes.value, version: props.room.version },
          'PUT',
        )
  if (done) {
    await Promise.all([roster(), chat.refresh()])
    message.value = '已更新成员状态。'
  }
}
async function report() {
  if (
    await save(`/api/v1/rooms/${props.room.id}/messages/${reportSeq.value}/reports`, {
      kind: kind.value,
      membership_id: props.room.membership_id,
    })
  ) {
    message.value = '举报已收到，可在我的举报查看进度。'
  }
}
defineExpose({ show })
</script>
<template>
  <dialog
    ref="dialog"
    class="sheet m-auto max-h-[85dvh] w-[min(92%,460px)] overflow-auto p-5 text-ink shadow-dialog backdrop:bg-ink/40"
    aria-labelledby="dialog-title"
  >
    <div class="mb-4 flex items-center justify-between gap-2">
      <h2 id="dialog-title" class="flex items-center gap-2 text-xl">
        <Megaphone v-if="mode === 'announcement'" aria-hidden="true" class="size-5 text-action" />
        <UsersRound v-if="mode === 'members'" aria-hidden="true" class="size-5 text-action" />
        {{ mode === 'report' ? '举报消息' : mode === 'members' ? '队伍成员' : '群公告' }}
      </h2>
      <Button size="icon" variant="ghost" aria-label="关闭" @click="dialog?.close()"
        ><X aria-hidden="true"
      /></Button>
    </div>
    <div class="grid gap-4">
      <form
        v-if="mode === 'announcement' && room.captain"
        @submit.prevent="publish"
        class="grid gap-4"
      >
        <label class="editor-field"
          >公告内容<textarea
            v-model="draft"
            class="editor-control"
            rows="5"
            maxlength="500"
            placeholder="输入队伍安排，留空即可清除公告"
          />
        </label>
        <p class="text-sm text-muted">{{ warning }}</p>
        <Button type="submit" :disabled="busy">保存公告</Button>
      </form>
      <p v-else-if="mode === 'announcement'" class="whitespace-pre-line wrap-anywhere">
        {{ room.announcement || '队长暂未发布公告。' }}
      </p>
      <template v-else-if="mode === 'members'">
        <label v-if="room.captain" class="editor-field"
          >禁言时长<select v-model="minutes" class="editor-control">
            <option :value="10">10 分钟</option>
            <option :value="60">1 小时</option>
            <option :value="1440">1 天</option>
            <option :value="10080">7 天</option>
          </select></label
        >
        <div v-if="loading" role="status">正在加载成员…</div>
        <div v-for="m in members" :key="m.id" class="border-b border-line pb-3">
          <div class="flex flex-wrap items-center gap-2">
            <strong class="wrap-anywhere">{{ m.nickname }}</strong><span
              v-if="m.captain"
              class="badge"
              >队长</span
            >
          </div>
          <p v-if="m.muted_until" class="text-sm text-muted">禁言至 {{ beijing(m.muted_until) }}</p>
          <div class="mt-2 flex gap-2" v-if="room.captain && !m.captain">
            <Button
              size="sm"
              variant="outline"
              :disabled="busy"
              @click="manage(m, m.muted_until ? 'unmute' : 'mute')"
              >{{ m.muted_until ? '解除禁言' : '禁言' }}</Button
            >
            <Button
              size="sm"
              variant="ghost"
              class="text-destructive"
              :disabled="busy"
              @click="manage(m, 'remove')"
              >移出队伍</Button
            >
          </div>
        </div>
        <RouterLink
          class="inline-flex min-h-11 items-center font-semibold text-action"
          :to="'/teams/' + room.team_id + '#apply'"
          >进入队伍管理 →</RouterLink
        >
      </template>
      <form v-else-if="!message" class="grid gap-4" @submit.prevent="report">
        <p class="text-sm text-muted">仅保存所选消息作为核查证据，无需复制聊天内容。</p>
        <label class="editor-field"
          >举报原因<select v-model="kind" class="editor-control">
            <option value="fraud">诱导转账或押金</option>
            <option value="contact">站外引流</option>
            <option value="abuse">骚扰或辱骂</option>
            <option value="other">其他违规</option>
          </select></label
        >
        <Button type="submit" :disabled="busy">提交举报</Button>
      </form>
      <FeedbackNote :problem="problem" :message="message" />
    </div>
  </dialog>
</template>
