<script setup lang="ts">
import SwipeDeck from '@/components/SwipeDeck.vue'
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft, Clock3, UsersRound } from '@lucide/vue'
import { useResource, beijing } from '@/lib/club'
import { useChat } from '@/lib/chat'
import { useAccount, avatarPattern } from '@/lib/account'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { type Team, states, reviews, useTeamWrite } from '@/lib/teams'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import AccountAvatar from '@/components/AccountAvatar.vue'
import ReportButton from '@/components/teams/ReportButton.vue'
import ApplyForm from '@/components/teams/ApplyForm.vue'
import Roster from '@/components/teams/TeamRoster.vue'
import Discussion from '@/components/teams/TeamDiscussion.vue'
const deck = ref<InstanceType<typeof SwipeDeck>>()
const route = useRoute()
const id = String(route.params.id)
const account = useAccount()
const { data: t, error, load } = useResource<Team>(`/api/v1/teams/${id}`)
const captain = computed(() => !!t.value && t.value.captain_public === account.profile?.id)
const { save, busy, problem: failure, message } = useTeamWrite()
async function exempt() {
  const item = t.value
  if (!item || busy.value || !confirm('只将当前版本转为免审发布，确认继续？')) return
  const done = await save(`/api/v1/admin/recruitments/${item.id}/reviews`, {
    action: 'exempt',
    version: item.version,
    revision: item.revision,
    reason: '本人确认',
  })
  if (done) {
    message.value = '已记录本次免审发布。'
    await reload()
  }
}
const refresh = ref(0)
async function reload() {
  await load()
  refresh.value++
}
// On approval the existing socket refreshes the room index. Recheck the
// server-side membership before showing the roster or the chat link.
const chat = useChat()
watch(
  () => t.value?.pending && chat.rooms.some((room) => room.team_id === id),
  (joined) => {
    if (joined) void reload()
  },
)
function resume() {
  if (document.visibilityState === 'visible') void reload()
}
let timer: ReturnType<typeof setTimeout> | undefined
watch(t, (v) => {
  clearTimeout(timer)
  if (v && !v.expired) {
    const remaining = Date.parse(v.deadline) - Date.now()
    if (remaining > 0) timer = setTimeout(reload, Math.min(2e9, remaining + 100))
  }
})
onMounted(() => document.addEventListener('visibilitychange', resume))
onUnmounted(() => {
  clearTimeout(timer)
  document.removeEventListener('visibilitychange', resume)
})
</script>
<template>
  <div class="wrap page-section mobile-detail">
    <div class="flex items-center gap-3 sm:contents">
      <RouterLink
        :to="t?.ride ? '/teams/carpool' : '/teams'"
        class="inline-flex min-h-11 shrink-0 items-center gap-2 text-sm font-semibold text-action sm:mb-4"
        ><ArrowLeft class="size-4" aria-hidden="true" />{{
          t?.ride ? '查看其他行程' : '查看其他队伍'
        }}</RouterLink
      >
      <h1 v-if="t && deck?.current" class="team-context ml-auto truncate text-muted sm:hidden">
        {{ t.title }}
      </h1>
    </div>
    <StatePanel
      v-if="error"
      kind="error"
      :title="error"
      description="招募可能已下架或队伍已解散。"
      :retry="reload"
    />
    <StatePanel v-else-if="!t" kind="loading" title="正在加载招募…" />
    <div
      v-else
      class="grid items-start gap-6 wrap-anywhere lg:grid-cols-[minmax(0,1.55fr)_minmax(320px,1fr)]"
    >
      <SwipeDeck
        ref="deck"
        label="队伍详情"
        :initial="route.hash === '#discussion' ? 2 : route.hash === '#apply' ? 1 : 0"
      >
        <article data-slide="招募详情" class="sheet editor-box grid min-w-0 gap-5">
          <div class="flex flex-wrap items-center gap-3 text-sm">
            <strong class="text-action">{{ t.module_name }}</strong>
            <span class="badge" :data-open="t.module_enabled && t.state === 'open'">{{
              !t.module_enabled ? '分类已停用' : t.ride && t.expired ? '已出发' : states[t.state]
            }}</span>
            <span class="text-muted" v-if="t.member || t.review !== 'removed'">{{
              reviews[t.review]
            }}</span>
          </div>
          <h1 class="text-balance">{{ t.title }}</h1>
          <div class="flex flex-wrap items-center gap-3 text-sm">
            <AccountAvatar
              class="size-9"
              :src="t.avatar_path && avatarPattern.test(t.avatar_path) ? t.avatar_path : null"
            />
            <span>队长 · {{ t.captain }}</span>
            <span v-if="t.creator !== t.captain" class="text-muted">由 {{ t.creator }} 发布</span>
          </div>
          <div
            class="flex flex-wrap items-center gap-x-6 gap-y-2 border-y border-line py-4 text-sm"
          >
            <span class="inline-flex items-center gap-2"
              ><UsersRound class="size-4 text-action" aria-hidden="true" />{{ t.member_count }} /
              {{ t.capacity }} 人<span
                v-if="t.module_enabled && t.state === 'open'"
                class="font-semibold text-action"
                >{{ t.ride ? '余 ' + t.vacancies + ' 座' : '还缺 ' + t.vacancies + ' 人' }}</span
              ></span
            >
            <span class="inline-flex items-center gap-2"
              ><Clock3 class="size-4 text-action" aria-hidden="true" />{{ beijing(t.deadline) }}
              {{ t.ride ? '出发' : '截止' }}（北京时间）</span
            >
          </div>
          <div
            v-for="(label, k) in t.ride
              ? { skills: '出行方式', schedule: '人均费用', tasks: '行程备注' }
              : { skills: '所需技能', tasks: '任务与分工', schedule: '协作时间' }"
            :key="k"
          >
            <h2 class="mb-2 text-lg">{{ label }}</h2>
            <p class="whitespace-pre-line">{{ t[k] }}</p>
          </div>
          <p v-if="t.ride" class="text-sm text-muted">
            请在群内核对集合点和车辆信息。平台未核验在校身份及驾驶资质，请勿预付费用。
          </p>
          <Button
            v-if="account.isSuper && t.own_revision && !t.removed && t.review === 'pending'"
            :disabled="busy"
            variant="outline"
            @click="exempt"
            >确认本版免审发布</Button
          >
          <FeedbackNote :problem="failure" :message="message" />
          <p v-if="t.removed" class="text-destructive">下架原因 · {{ t.removal_reason }}</p>
          <div class="flex flex-wrap items-center justify-between gap-2 text-sm text-muted">
            <span>第 {{ t.revision }} 版 · {{ beijing(t.updated_at) }} 更新</span>
            <span v-if="captain" class="w-full text-xs">招募编号 · {{ t.id }}</span>
            <ReportButton
              v-if="account.profile && !captain && !t.removed && t.state !== 'paused'"
              :team-id="id"
              :revision="t.revision"
            />
          </div>
        </article>
        <aside
          :data-slide="
            t.member
              ? captain
                ? '队伍管理'
                : '队伍成员'
              : t.pending
                ? '我的申请'
                : t.state === 'open' && t.module_enabled
                  ? t.ride
                    ? '申请同行'
                    : '申请加入'
                  : '招募状态'
          "
          class="min-w-0 lg:col-start-2 lg:row-span-2"
        >
          <Roster v-if="t.member" :team="t" :captain="captain" :key="refresh" @refresh="reload" />
          <div v-else class="sheet editor-box grid gap-4">
            <template v-if="!t.module_enabled"
              ><h2>该分类已停用</h2>
              <p>暂不接受申请或通过审批。</p></template
            >
            <template v-else-if="t.pending"
              ><h2>已提交申请</h2>
              <p>审批结果将发送到站内通知。</p>
              <RouterLink class="text-action" to="/me/applications"
                >查看我的申请</RouterLink
              ></template
            >
            <template v-else-if="t.state !== 'open'"
              ><h2>暂不接受申请</h2>
              <p>
                {{
                  t.state === 'full'
                    ? '队伍已满。如有成员退出，名额会自动恢复。'
                    : '本次招募已停止，仍可查看公开讨论。'
                }}
              </p></template
            >
            <ApplyForm
              v-else-if="account.profile"
              :id="id"
              :key="t.ride ? t.revision : id"
              :ride-revision="t.ride ? t.revision : undefined"
              @sent="reload"
            />
            <template v-else
              ><h2>{{ t.ride ? '想一起同行？' : '想加入这支队伍？' }}</h2>
              <p>
                {{
                  t.ride
                    ? '申请 1 个座位，队长通过后自动加入群聊。'
                    : '填写个人介绍、技术能力和申请理由，等待队长审批。'
                }}
              </p>
              <Button as-child
                ><RouterLink :to="{ path: '/login', query: { next: '/teams/' + id + '#apply' } }">{{
                  t.ride ? '登录后申请同行' : '登录后申请加入'
                }}</RouterLink></Button
              ></template
            >
          </div>
        </aside>
        <Discussion
          data-slide="公开讨论"
          v-if="!t.removed && t.state !== 'paused'"
          :team="t"
          :captain="captain"
        />
      </SwipeDeck>
    </div>
  </div>
</template>
