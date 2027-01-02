<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAccount } from '@/lib/account'
import { ArrowLeft, ShieldCheck } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import RideRoute from '@/components/teams/RideRoute.vue'
import { localInput, toUTC, useResource } from '@/lib/club'
import {
  type Team,
  type TeamModule,
  type Ride,
  modes,
  risky,
  warning,
  useTeamWrite,
} from '@/lib/teams'
const { team } = defineProps<{ team?: Team }>()
const { data: modules, error, load } = useResource<TeamModule[]>('/api/v1/team-modules')
const current = computed(() => modules.value?.find((m) => m.code === 'carpool'))
const router = useRouter()
const account = useAccount()
const reviewNotice = computed(() => {
  if (team?.removed) return '已下架，保存后需由其他管理员复核。'
  if (account.isSuper && (!team || team.own_revision)) return '本人行程将免审发布。'
  return team ? '保存后重新进入审核。' : '发布后公开展示并进入审核。'
})
const origin = ref(team?.ride?.origin ?? ''),
  destination = ref(team?.ride?.destination ?? '')
const mode = ref<Ride['mode']>(team?.ride?.mode ?? 'taxi')
const departure = ref(localInput(team?.deadline ?? null))
const cost = ref<number | ''>(team?.ride?.cost ?? '')
const capacity = ref(team?.capacity ?? 4)
const tasks = ref(team?.tasks ?? '')
const locked = (team?.member_count ?? 1) > 1
const { save, busy, problem } = useTeamWrite()
const preview = ref(false)
function place(s: string) {
  return s.normalize('NFKC').replace(/\s/g, '').toLowerCase()
}
async function submit() {
  problem.value = ''
  if (
    !place(origin.value) ||
    !place(destination.value) ||
    place(origin.value) === place(destination.value)
  ) {
    problem.value = '请填写两个不同的公共地标。'
  } else if ([origin.value, destination.value, tasks.value].some(risky)) {
    problem.value = warning
  } else if (!(Date.parse(departure.value + '+08:00') > Date.now())) {
    problem.value = '请选择未来的出发时间（北京时间）。'
  }
  if (problem.value) {
    preview.value = false
    return
  }
  if (!preview.value) {
    preview.value = true
    return
  }
  const ride: Ride = {
    origin: origin.value.trim(),
    destination: destination.value.trim(),
    mode: mode.value,
    cost: cost.value === '' ? null : cost.value,
  }
  const id = await save(
    team ? `/api/v1/teams/${team.id}` : '/api/v1/teams',
    {
      category: 'carpool',
      ride,
      deadline:
        team && departure.value === localInput(team.deadline)
          ? team.deadline
          : toUTC(departure.value),
      capacity: capacity.value,
      tasks: tasks.value.trim() || '集合细节请在队伍群聊确认。',
      version: team?.version,
    },
    team ? 'PATCH' : 'POST',
    !team,
  )
  if (id) await router.replace('/teams/' + id)
}
function backToEdit() {
  preview.value = false
  problem.value = ''
}
</script>
<template>
  <div class="wrap page-section max-w-3xl compact-group">
    <RouterLink
      class="inline-flex min-h-11 items-center gap-2 text-sm font-medium text-action"
      :to="team ? '/teams/' + team.id : '/teams/carpool'"
      ><ArrowLeft class="size-4" aria-hidden="true" />返回{{
        team ? '行程' : (current?.name ?? '拼车')
      }}</RouterLink
    >
    <h1 class="mb-4 max-sm:text-2xl">{{ team ? '编辑行程' : '发起拼车' }}</h1>
    <StatePanel v-if="error" kind="error" :title="error" :retry="load" />
    <StatePanel v-else-if="!modules" kind="loading" title="正在加载…" />
    <StatePanel
      v-else-if="!current || team?.expired"
      kind="empty"
      :title="team?.expired ? '已过出发时间，不能修改行程' : '拼车暂未开放'"
    />
    <form v-else class="sheet editor-box grid gap-4 max-sm:gap-3" @submit.prevent="submit">
      <template v-if="!preview">
        <p class="flex items-start gap-2 text-sm text-muted">
          <ShieldCheck
            class="mt-0.5 size-4 shrink-0 text-success"
            aria-hidden="true"
          />只填公共地标，具体位置进群后确认。请勿留联系方式、收取押金或预付款。
        </p>
        <RideRoute
          v-model:origin="origin"
          v-model:destination="destination"
          required
          :disabled="locked"
        />
        <div class="grid min-w-0 items-end gap-3 sm:grid-cols-2">
          <label class="editor-field min-w-0"
            >出发时间（北京时间）<input
              type="datetime-local"
              class="editor-control"
              required
              v-model="departure"
              :disabled="locked"
          /></label>
          <label class="editor-field"
            >出行方式<select v-model="mode" class="editor-control" :disabled="locked">
              <option v-for="(name, key) in modes" :key="key" :value="key">{{ name }}</option>
            </select></label
          >
        </div>
        <div class="grid grid-cols-2 gap-3">
          <label class="editor-field"
            >总人数（含自己）<input
              v-model.number="capacity"
              class="editor-control"
              type="number"
              :min="Math.max(2, team?.member_count ?? 1)"
              max="7"
              required
          /></label>
          <label class="editor-field"
            >预计每人（元）<input
              v-model.number="cost"
              class="editor-control"
              type="number"
              min="0"
              max="999"
              placeholder="实际平摊"
              :disabled="locked"
          /></label>
        </div>
        <p class="text-sm text-muted">
          每人 1 座，共 2 至 7 人。费用留空按实际平摊，填 0 表示免费。
        </p>
        <label class="editor-field"
          >行程备注<textarea
            class="editor-control"
            rows="2"
            v-model="tasks"
            maxlength="300"
            placeholder="例如 行李箱尺寸、可等待时间（选填）"
          />
        </label>
        <p v-if="team" class="text-sm text-muted">
          {{
            team.removed ? '已下架，保存后需复核。' : ''
          }}有待审批申请或已有同行成员时，仅可调整总人数和行程备注。
        </p>
      </template>
      <div v-else class="grid min-w-0 gap-3 wrap-anywhere">
        <h2>{{ origin }} → {{ destination }}</h2>
        <p>{{ departure.replace('T', ' ') }} 出发 · 北京时间</p>
        <p>
          {{ modes[mode] }} · 共 {{ capacity }} 人 ·
          {{
            cost === '' ? '按实际费用平摊' : cost === 0 ? '免费同行' : '预计每人 ' + cost + ' 元'
          }}
        </p>
        <p class="whitespace-pre-line">{{ tasks.trim() || '集合细节请在队伍群聊确认。' }}</p>
        <p class="text-sm text-muted">
          {{ reviewNotice }}到出发时间自动停止招募。平台不提供收款服务。
        </p>
      </div>
      <FeedbackNote :problem="problem" />
      <div class="flex gap-2">
        <Button type="submit" :disabled="busy">{{
          preview ? (team ? '确认保存' : '确认发布') : '预览行程'
        }}</Button>
        <Button v-if="preview" type="button" variant="outline" :disabled="busy" @click="backToEdit"
          >返回修改</Button
        >
      </div>
    </form>
  </div>
</template>
