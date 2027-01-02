<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useChat } from '@/lib/chat'
import { useRouter } from 'vue-router'
import { useResource, beijing } from '@/lib/club'
import { useList, type Member, type Application, type Team, useTeamWrite } from '@/lib/teams'
import { Button } from '@/components/ui/button'
import SwipeDeck from '@/components/SwipeDeck.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import Pager from './TeamPager.vue'
const props = defineProps<{ team: Team; captain: boolean }>()
const emit = defineEmits<{ refresh: [] }>()
const router = useRouter()
const chat = useChat()
const room = computed(() => chat.rooms.find((r) => r.team_id === props.team.id))
onMounted(() => {
  if (!room.value) void chat.refresh()
})
const url = `/api/v1/teams/${props.team.id}` as const
const { data: members, error, load } = useResource<Member[]>(`${url}/members`)
const page = ref(1)
const apps = useList<Application>(() =>
  props.captain ? `${url}/applications?page=${page.value}` : null,
)
const { busy, problem, save } = useTeamWrite()
const texts = {
  remove: '移除正式成员',
  transfer: '转让队长身份给',
  leave: '退出队伍',
  dissolve: '解散队伍并归档讨论和群聊',
  close: '关闭招募并取消所有待审申请',
  reopen: '重新开放招募',
}
async function operate(action: keyof typeof texts, m?: Member) {
  if (!confirm('确认' + texts[action] + (m ? '「' + m.nickname + '」' : '') + '？')) return
  const result =
    action === 'remove' && m
      ? await save(`${url}/members/${m.id}`, {}, 'DELETE')
      : await save(`${url}/${action}`, { version: props.team.version, member_id: m?.id })
  if (!result) return
  if (action === 'leave' || action === 'dissolve') await router.replace('/me/teams')
  else emit('refresh')
}
async function decide(a: Application, decision: 'approve' | 'reject') {
  if (
    !confirm('确认' + (decision === 'approve' ? '通过' : '拒绝') + '「' + a.nickname + '」的申请？')
  )
    return
  if (await save(`/api/v1/applications/${a.id}/decision`, { version: a.version, decision }))
    emit('refresh')
}
</script>
<template>
  <section class="roster sheet editor-box grid gap-5">
    <h2 :class="{ 'max-sm:sr-only': captain }">{{ captain ? '管理队伍' : '队伍成员' }}</h2>
    <p class="text-sm text-muted">
      已加入 {{ team.member_count }} / {{ team.capacity }} 人。<RouterLink
        class="inline-flex items-center min-h-11 font-semibold text-action"
        :to="room ? '/messages/' + room.id : '/messages'"
        >进入队伍群聊{{ room?.unread ? ' · ' + room.unread + ' 条未读' : '' }} →</RouterLink
      >
    </p>
    <div class="roster-controls flex flex-wrap gap-2">
      <template v-if="captain">
        <Button
          v-if="team.module_enabled && !(team.ride && team.expired)"
          variant="outline"
          as-child
          ><RouterLink :to="'/teams/' + team.id + '/edit'">编辑招募</RouterLink></Button
        >
        <Button v-if="!team.closed" :disabled="busy" variant="outline" @click="operate('close')"
          >关闭招募</Button
        >
        <Button
          v-else
          :disabled="
            busy || !team.module_enabled || team.expired || team.removed || !team.vacancies
          "
          variant="outline"
          @click="operate('reopen')"
          >重新开放</Button
        >
        <Button
          variant="ghost"
          class="text-destructive"
          :disabled="busy"
          @click="operate('dissolve')"
          >解散队伍</Button
        >
      </template>
      <Button v-else variant="outline" :disabled="busy" @click="operate('leave')">退出队伍</Button>
    </div>
    <FeedbackNote :problem="problem" />
    <Button v-if="problem" variant="outline" @click="emit('refresh')">刷新队伍状态</Button>
    <template v-if="captain">
      <h3 class="text-lg">待审批申请</h3>
      <StatePanel
        v-if="apps.problem.value"
        kind="error"
        :title="apps.problem.value"
        :retry="apps.load"
      />
      <p v-else-if="apps.loading.value" role="status">加载申请…</p>
      <p v-else-if="!apps.rows.value.length" class="text-muted">暂无待审批申请。</p>
      <SwipeDeck v-else label="待审批申请">
        <article
          data-slide=""
          v-for="a in apps.rows.value"
          :key="a.id"
          class="grid gap-1.5 rounded-xl bg-paper p-3 sm:gap-2 sm:p-4"
        >
          <div class="flex flex-wrap items-center justify-between gap-1 sm:contents">
            <strong>{{ a.nickname }}</strong><span class="text-sm text-muted">{{
              beijing(a.created_at)
            }}</span>
          </div>
          <p>介绍 · {{ a.intro }}</p>
          <p>{{ a.carpool ? '行李' : '技能' }} · {{ a.skills }}</p>
          <p>{{ a.carpool ? '留言' : '理由' }} · {{ a.reason }}</p>
          <div class="grid grid-cols-2 gap-2 sm:flex sm:flex-wrap">
            <Button
              :disabled="busy || !team.module_enabled || team.state !== 'open'"
              @click="decide(a, 'approve')"
              >通过申请</Button
            >
            <Button :disabled="busy" variant="outline" @click="decide(a, 'reject')"
              >拒绝申请</Button
            >
          </div>
        </article>
      </SwipeDeck>
      <Pager v-model="page" :more="apps.more.value" />
    </template>
    <h3 v-if="captain" class="text-lg">队伍成员</h3>
    <StatePanel v-if="error" kind="error" :title="error" :retry="load" />
    <div
      v-for="m in members"
      :key="m.id"
      class="flex flex-wrap items-center justify-between gap-1 border-b border-line pb-2"
    >
      <span>{{ m.nickname }} <span v-if="m.captain" class="badge">队长</span></span>
      <div v-if="captain && !m.captain" class="flex flex-wrap gap-2">
        <Button size="sm" variant="ghost" :disabled="busy" @click="operate('transfer', m)"
          >转让队长</Button
        >
        <Button
          size="sm"
          variant="ghost"
          class="text-destructive"
          :disabled="busy"
          @click="operate('remove', m)"
          >移除成员</Button
        >
      </div>
    </div>
    <p v-if="captain" class="text-sm text-muted">队长退出前须先转让队长身份或解散队伍。</p>
  </section>
</template>

<style scoped>
@media (max-width: 639px) {
  .roster.editor-box {
    gap: 9px;
  }
  .roster-controls :deep([data-slot='button']) {
    padding-inline: 6px;
    font-size: 14px;
    flex: 1 0 max-content;
  }
}
</style>
