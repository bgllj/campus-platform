<script setup lang="ts">
import { ref, reactive, onMounted, computed, nextTick, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Button } from '@/components/ui/button'
import SwipeDeck from '@/components/SwipeDeck.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import { useAccount } from '@/lib/account'
import { readData, explain } from '@/lib/api'
import RideEditor from './RideEditor.vue'
import { localInput, toUTC, useResource } from '@/lib/club'
import { type Draft, type Team, warning, type TeamModule, risky, useTeamWrite } from '@/lib/teams'
const route = useRoute(),
  router = useRouter(),
  account = useAccount()
const id = String(route.params.id || '')
const mine = ref(!id)
const draft = reactive<Draft>({
  title: '',
  category: 'project',
  capacity: 3,
  deadline: '',
  tasks: '',
  skills: '',
  schedule: '',
})
const { busy, problem, save } = useTeamWrite()
const rideTeam = ref<Team>()
const {
  data: modules,
  error: moduleError,
  load: loadModules,
} = useResource<TeamModule[]>('/api/v1/team-modules')
const categories = computed(() => modules.value?.filter((m) => m.code !== 'carpool') ?? [])
const selected = computed(() => categories.value.find((m) => m.code === draft.category))
const rideModule = computed(() => modules.value?.find((m) => m.code === 'carpool'))
watch(categories, (items) => {
  if (id) return
  const preferred = items.find((m) => m.code === route.query.category)
  draft.category =
    preferred?.code ?? items.find((m) => m.code === 'project')?.code ?? items[0]?.code ?? ''
})
const loaded = ref(!id),
  error = ref(''),
  count = ref(1),
  preview = ref(false),
  removed = ref(false)
const fields = [
  { key: 'title', name: '招募标题', limit: 60, hint: '一句话描述项目和需要的角色' },
  { key: 'skills', name: '所需技能', limit: 200, hint: '例如 Vue、界面设计或数据分析' },
  { key: 'tasks', name: '任务与分工', limit: 2000, hint: '目标、已有进展、各角色负责的部分' },
  { key: 'schedule', name: '协作时间', limit: 200, hint: '例如每周六下午，线上协作两小时' },
] as const
const blocked = computed(() => fields.find((f) => risky(draft[f.key])))
const deck = ref<InstanceType<typeof SwipeDeck>>()
const groups = [
  { label: '招募内容', fields: fields.slice(0, 3) },
  { label: '队伍设置', fields: fields.slice(3) },
]
const invalid = ref('')
async function load() {
  if (!id) return
  error.value = ''
  try {
    const t = (await readData(`/api/v1/teams/${id}`)) as Team
    if (t.captain_public !== account.profile?.id) {
      error.value = '仅当前队长可以编辑招募。'
      return
    }
    if (t.ride) {
      rideTeam.value = t
      return
    }
    for (const f of fields) draft[f.key] = t[f.key]
    draft.version = t.version
    draft.deadline = localInput(t.deadline)
    draft.category = t.category
    draft.capacity = t.capacity
    count.value = t.member_count
    mine.value = t.own_revision
    removed.value = t.removed
    loaded.value = true
  } catch (e) {
    error.value = explain(e)
  }
}
onMounted(load)
async function submit() {
  if (busy.value) return
  if (deck.value?.hasNext) {
    deck.value.show(1)
    return
  }
  const bad = fields.find((f) => !draft[f.key].trim() || risky(draft[f.key]))
  problem.value = ''
  invalid.value = ''
  if (bad) {
    invalid.value = bad.key
    problem.value =
      bad === blocked.value ? '请检查' + bad.name + '。' + warning : '请填写' + bad.name + '。'
  } else if (
    !Number.isInteger(draft.capacity) ||
    draft.capacity < Math.max(count.value, 2) ||
    draft.capacity > 100
  ) {
    invalid.value = 'capacity'
    problem.value = '总容量应为 2 至 100 的整数，且不能少于现有成员。'
  } else if (
    !draft.deadline ||
    !Number.isFinite(Date.parse(draft.deadline + '+08:00')) ||
    Date.parse(draft.deadline + '+08:00') <= Date.now()
  ) {
    invalid.value = 'deadline'
    problem.value = '请选择未来的截止时间（北京时间）。'
  }
  if (problem.value) {
    preview.value = false
    await nextTick()
    const control = document.getElementById(invalid.value)
    const panel = control?.closest<HTMLElement>('[data-slide]')
    if (panel) deck.value?.show(panel, true)
    control?.focus()
    return
  }
  if (!preview.value) {
    preview.value = true
    await nextTick()
    document.getElementById('review')?.focus()
    return
  }
  const result = await save(
    id ? `/api/v1/teams/${id}` : '/api/v1/teams',
    { ...draft, deadline: toUTC(draft.deadline) },
    id ? 'PATCH' : 'POST',
    !id,
  )
  if (result) await router.replace('/teams/' + result)
}
</script>
<template>
  <RideEditor v-if="rideTeam" :team="rideTeam" />
  <div v-else class="wrap page-section max-w-3xl team-edit">
    <RouterLink
      class="inline-flex min-h-11 items-center text-action"
      :to="id ? '/teams/' + id : '/teams'"
      >← 返回{{ id ? '队伍' : '找队友' }}</RouterLink
    >
    <h1 class="mb-3">{{ id ? '编辑招募' : '发起招募' }}</h1>
    <StatePanel v-if="error" kind="error" :title="error" :retry="load" />
    <StatePanel v-else-if="moduleError" kind="error" :title="moduleError" :retry="loadModules" />
    <StatePanel v-else-if="!modules || !loaded" kind="loading" title="正在加载…" />
    <StatePanel v-else-if="!selected" kind="empty" title="暂无可用的招募分类">
      <RouterLink v-if="!id && rideModule" class="text-action" to="/teams/carpool/new"
        >发起拼车</RouterLink
      >
    </StatePanel>
    <form v-else class="sheet editor-box grid gap-5" novalidate @submit.prevent="submit">
      <p class="text-sm text-muted" :class="{ 'hidden sm:block': !preview }">
        {{
          removed
            ? '当前已下架，修改后需要管理员复核才能恢复。'
            : account.isSuper && mine
              ? '本人招募将免审发布，内容安全检查和举报处理仍然生效。'
              : id
                ? '保存后沿用原编号并重新进入审核，主动关闭的招募需手动重开。'
                : '发布后立即公开并进入后审。你将成为队长，评论区和专属群聊房间同时创建。'
        }}
      </p>
      <template v-if="!preview">
        <SwipeDeck ref="deck" label="编辑招募">
          <div
            v-for="(group, index) in groups"
            :key="group.label"
            :data-slide="group.label"
            class="grid gap-2.5 p-1 sm:contents"
          >
            <div v-if="index === 0" class="grid gap-1">
              <div class="flex items-end gap-2">
                <label class="editor-field min-w-0 flex-1"
                  >招募类别<select class="editor-control" v-model="draft.category">
                    <option v-for="m in categories" :key="m.code" :value="m.code">
                      {{ m.name }}
                    </option>
                  </select></label
                >
                <RouterLink
                  v-if="!id && rideModule"
                  class="inline-flex min-h-11 items-center text-sm text-action"
                  to="/teams/carpool/new"
                  >{{ rideModule.name }} →</RouterLink
                >
              </div>
              <p v-if="selected.description" class="text-sm text-muted wrap-anywhere">
                {{ selected.description }}
              </p>
            </div>
            <label class="editor-field" v-for="field in group.fields" :key="field.key"
              >{{ field.name }}
              <textarea
                v-if="field.key === 'tasks'"
                :id="field.key"
                rows="5"
                required
                :aria-invalid="invalid === field.key"
                class="editor-control"
                :maxlength="field.limit"
                :placeholder="field.hint"
                v-model="draft[field.key]"
              />
              <input
                v-else
                :id="field.key"
                required
                class="editor-control"
                :aria-invalid="invalid === field.key"
                :maxlength="field.limit"
                :placeholder="field.hint"
                v-model="draft[field.key]"
              />
            </label>
            <div v-if="index === 1" class="grid gap-3 sm:gap-4 sm:grid-cols-2">
              <label class="editor-field"
                >总容量（含队长）<input
                  id="capacity"
                  class="editor-control"
                  type="number"
                  min="2"
                  max="100"
                  required
                  :aria-invalid="invalid === 'capacity'"
                  v-model.number="draft.capacity"
              /></label>
              <label class="editor-field"
                >截止时间（北京时间）<input
                  id="deadline"
                  class="editor-control"
                  type="datetime-local"
                  required
                  :aria-invalid="invalid === 'deadline'"
                  v-model="draft.deadline"
              /></label>
            </div>
          </div>
        </SwipeDeck>
        <p class="text-sm" :class="blocked ? 'text-destructive' : 'text-muted'">{{ warning }}</p>
      </template>
      <div v-else class="grid gap-4">
        <h2 tabindex="-1" id="review">发布预览</h2>
        <p>{{ selected.name }} · {{ draft.deadline.replace('T', ' ') }} 截止</p>
        <p v-for="f in fields" :key="f.key" class="whitespace-pre-line">
          <strong class="block">{{ f.name }}</strong>{{ draft[f.key] }}
        </p>
      </div>
      <p :class="{ 'hidden sm:block': deck?.hasNext }">
        现有 {{ count }} 人 · 还缺 {{ Math.max(0, (draft.capacity || 0) - count) }} 人
      </p>
      <FeedbackNote :problem="problem" />
      <div class="flex flex-wrap gap-3">
        <Button type="submit" :disabled="busy">{{
          preview ? (id ? '确认保存' : '确认发布') : deck?.hasNext ? '下一步' : '预览招募'
        }}</Button>
        <Button
          v-if="preview"
          :disabled="busy"
          variant="outline"
          type="button"
          @click="preview = false"
          >继续编辑</Button
        >
      </div>
    </form>
  </div>
</template>

<style scoped>
@media (max-width: 639px) {
  .team-edit {
    padding-block: 4px 12px;
  }
  .team-edit h1 {
    font-size: 24px;
    margin-bottom: 9px;
  }
  .team-edit > a {
    font-size: 14px;
  }
  .team-edit form {
    gap: 10px;
    padding: 0 12px 14px;
  }
  .team-edit .editor-field {
    gap: 3px;
    font-size: 15px;
  }
  .team-edit textarea {
    height: 76px;
  }
  .team-edit button[type='submit'] {
    flex: 1;
  }
  .team-edit :deep(.swipe-tabs) {
    margin-bottom: 7px;
  }
  .team-edit #review {
    margin-top: 16px;
  }
  .team-edit form > p:first-child:not(.hidden) {
    padding-top: 14px;
  }
}
</style>
