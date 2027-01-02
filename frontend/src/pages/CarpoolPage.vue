<script setup lang="ts">
import { computed, reactive, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Plus, Search, ShieldCheck } from '@lucide/vue'
import SwipeDeck from '@/components/SwipeDeck.vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import TeamCard from '@/components/teams/TeamCard.vue'
import TeamPager from '@/components/teams/TeamPager.vue'
import RideRoute from '@/components/teams/RideRoute.vue'
import { useResource } from '@/lib/club'
import { type TeamModule, type Team, modes, useList } from '@/lib/teams'
const { data: modules, error, load: refresh } = useResource<TeamModule[]>('/api/v1/team-modules')
const current = computed(() => modules.value?.find((m) => m.code === 'carpool'))
const route = useRoute(),
  router = useRouter()
function applied() {
  const field = (k: string) =>
    typeof route.query[k] === 'string' ? route.query[k].trim().slice(0, 24) : ''
  return {
    origin: field('origin'),
    destination: field('destination'),
    day: field('day'),
    mode: field('mode'),
  }
}
const input = reactive(applied())
watch(
  () => route.query,
  () => Object.assign(input, applied()),
)
const filtered = computed(() => Object.values(applied()).some(Boolean))
function search(fields = input, p = 1) {
  const query: Record<string, string> = {}
  for (const [k, v] of Object.entries(fields)) if (v.trim()) query[k] = v.trim()
  if (p > 1) query.page = String(p)
  void router.push({ path: route.path, query })
}
function reset() {
  Object.assign(input, { origin: '', destination: '', mode: '', day: '' })
  search()
}
const page = computed({
  get: () => Math.min(100000, Math.max(1, parseInt(String(route.query.page)) || 1)),
  set: (p) => search(applied(), p),
})
const { rows, more, loading, problem, load } = useList<Team>(() => {
  if (!current.value) return null
  const params = new URLSearchParams({ category: 'carpool', page: String(page.value) })
  for (const [k, v] of Object.entries(applied())) if (v) params.set(k, v)
  return `/api/v1/teams?${params}`
}, true)
</script>
<template>
  <div class="wrap page-section compact-group">
    <TeamLinks />
    <StatePanel v-if="error" kind="error" :title="error" :retry="refresh" />
    <StatePanel v-else-if="!modules" kind="loading" title="正在加载拼车…" />
    <StatePanel v-else-if="!current" kind="empty" title="拼车暂未开放"
      ><RouterLink to="/me/teams" class="text-action">查看我的队伍</RouterLink></StatePanel
    >
    <template v-else>
      <div class="mt-1 mb-2 flex flex-wrap items-center justify-between gap-1 sm:my-6">
        <h1 class="wrap-anywhere max-sm:text-2xl">{{ current.name }}</h1>
        <Button class="rounded-full" as-child
          ><RouterLink to="/teams/carpool/new"
            ><Plus aria-hidden="true" />发起拼车</RouterLink
          ></Button
        >
        <p v-if="current.description" class="w-full wrap-anywhere text-sm text-muted sm:text-base">
          {{ current.description }}
        </p>
      </div>
      <form
        role="search"
        class="sheet grid min-w-0 items-end gap-2 sm:gap-3 p-3 sm:p-5 lg:grid-cols-[minmax(0,1fr)_12rem_11rem_auto]"
        @submit.prevent="search()"
      >
        <RideRoute v-model:origin="input.origin" v-model:destination="input.destination" />
        <div class="grid min-w-0 grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] gap-2 lg:contents">
          <label class="editor-field min-w-0"
            >出发日期<input class="editor-control min-w-0" v-model="input.day" type="date"
          /></label>
          <label class="editor-field min-w-0"
            >出行方式<select class="editor-control" v-model="input.mode">
              <option value="">全部方式</option>
              <option v-for="(name, code) in modes" :key="code" :value="code">{{ name }}</option>
            </select></label
          >
        </div>
        <div class="flex gap-1">
          <Button type="submit" class="flex-1"><Search aria-hidden="true" />查找行程</Button>
          <Button type="button" variant="ghost" @click="reset">重置</Button>
        </div>
      </form>
      <div class="my-2 flex flex-wrap items-center justify-between gap-1 text-sm sm:my-6">
        <h2 class="text-base">
          近期出发 <span class="ml-1 text-sm font-normal text-muted">按北京时间排序</span>
        </h2>
        <p class="inline-flex items-center gap-1 text-muted max-sm:text-xs">
          <ShieldCheck
            class="size-4 text-success"
            aria-hidden="true"
          />群内确认集合点，切勿预付车费或押金。
        </p>
      </div>
      <StatePanel
        v-if="problem"
        kind="error"
        title="无法加载行程"
        :description="problem"
        :retry="load"
      />
      <StatePanel v-else-if="loading" kind="loading" title="查找行程中…" />
      <div v-else-if="rows.length" class="gap-5 sm:grid sm:grid-cols-2 lg:grid-cols-3">
        <SwipeDeck label="拼车行程"
          ><TeamCard data-slide="" v-for="team in rows" :key="team.id" :team="team"
        /></SwipeDeck>
      </div>
      <StatePanel
        v-else
        kind="empty"
        class="sheet"
        :title="filtered ? '没有匹配的行程' : '暂无待出发的行程'"
        :description="
          filtered ? '试试附近地标，或放宽日期限制。' : '发起一趟行程，邀请顺路的同学同行。'
        "
      >
        <Button v-if="filtered" variant="outline" @click="reset">清空筛选</Button>
        <Button v-else as-child variant="outline"
          ><RouterLink to="/teams/carpool/new">发布第一趟行程</RouterLink></Button
        >
      </StatePanel>
      <TeamPager v-model="page" :more="more" class="mt-4" />
    </template>
  </div>
</template>
