<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft, Clock3, UsersRound } from '@lucide/vue'
import { useResource, beijing } from '@/lib/club'
import { useAccount, avatarPattern } from '@/lib/account'
import { type Team, categories, states, reviews } from '@/lib/teams'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import AccountAvatar from '@/components/AccountAvatar.vue'
import ReportButton from '@/components/teams/ReportButton.vue'
import ApplyForm from '@/components/teams/ApplyForm.vue'
import Roster from '@/components/teams/TeamRoster.vue'
import Discussion from '@/components/teams/TeamDiscussion.vue'
const id = String(useRoute().params.id)
const account = useAccount()
const { data: t, error, load } = useResource<Team>(`/api/v1/teams/${id}`)
const captain = computed(() => !!t.value && t.value.captain_public === account.profile?.id)
const refresh = ref(0)
async function reload() {
  await load()
  refresh.value++
}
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
  <div class="wrap page-section">
    <RouterLink
      to="/teams"
      class="mb-4 inline-flex min-h-11 items-center gap-2 text-sm font-semibold text-action"
      ><ArrowLeft class="size-4" aria-hidden="true" />查看其他队伍</RouterLink
    >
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
      <article class="sheet editor-box grid min-w-0 gap-5">
        <div class="flex flex-wrap items-center gap-3 text-sm">
          <strong class="text-action">{{ categories[t.category] }}</strong>
          <span class="badge" :data-open="t.state === 'open'">{{ states[t.state] }}</span>
          <span class="text-muted" v-if="t.member || t.review === 'pending'">{{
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
        <div class="flex flex-wrap items-center gap-x-6 gap-y-2 border-y border-line py-4 text-sm">
          <span class="inline-flex items-center gap-2"
            ><UsersRound class="size-4 text-action" aria-hidden="true" />{{ t.member_count }} /
            {{ t.capacity }} 人<span v-if="t.state === 'open'" class="font-semibold text-action"
              >还缺 {{ t.vacancies }} 人</span
            ></span
          >
          <span class="inline-flex items-center gap-2"
            ><Clock3 class="size-4 text-action" aria-hidden="true" />{{
              beijing(t.deadline)
            }}
            截止（北京时间）</span
          >
        </div>
        <div
          v-for="(label, k) in { skills: '所需技能', tasks: '任务与分工', schedule: '协作时间' }"
          :key="k"
        >
          <h2 class="mb-2 text-lg">{{ label }}</h2>
          <p class="whitespace-pre-line">{{ t[k] }}</p>
        </div>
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
      <aside class="min-w-0 lg:col-start-2 lg:row-span-2">
        <Roster v-if="t.member" :team="t" :captain="captain" :key="refresh" @refresh="reload" />
        <div v-else class="sheet editor-box grid gap-4">
          <template v-if="t.pending"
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
          <ApplyForm v-else-if="account.profile" :id="id" @sent="reload" />
          <template v-else
            ><h2>想加入这支队伍？</h2>
            <p>填写个人介绍、技术能力和申请理由，等待队长审批。</p>
            <Button as-child
              ><RouterLink :to="{ path: '/login', query: { next: '/teams/' + id } }"
                >登录后申请加入</RouterLink
              ></Button
            ></template
          >
        </div>
      </aside>
      <Discussion v-if="!t.removed && t.state !== 'paused'" :team="t" :captain="captain" />
    </div>
  </div>
</template>
