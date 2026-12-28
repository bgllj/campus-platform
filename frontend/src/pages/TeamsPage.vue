<script setup lang="ts">
import SwipeDeck from '@/components/SwipeDeck.vue'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Plus, Search } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import TeamCard from '@/components/teams/TeamCard.vue'
import Pager from '@/components/teams/TeamPager.vue'
import { useList, categories, type Team } from '@/lib/teams'
const route = useRoute(),
  router = useRouter()
const mine = route.name === 'mine'
const keyword = computed(() =>
  typeof route.query.q === 'string' ? route.query.q.trim().slice(0, 64) : '',
)
const category = computed(() =>
  typeof route.query.category === 'string' && Object.hasOwn(categories, route.query.category)
    ? route.query.category
    : '',
)
const text = ref(keyword.value)
watch(keyword, (v) => (text.value = v))
function filter(cat = category.value, q = text.value.trim(), page = 1) {
  void router.push({
    path: route.path,
    query: { q: q || undefined, category: cat || undefined, page: page > 1 ? page : undefined },
  })
}
const page = computed({
  get: () => Math.min(100000, Math.max(1, parseInt(String(route.query.page)) || 1)),
  set: (v) => filter(category.value, keyword.value, v),
})
const { rows, more, problem, load, loading } = useList<Team>(
  () =>
    mine
      ? `/api/v1/me/teams?page=${page.value}`
      : `/api/v1/teams?page=${page.value}&q=${encodeURIComponent(keyword.value)}${category.value ? '&category=' + category.value : ''}`,
  true,
)
</script>
<template>
  <div class="wrap page-section teams-index">
    <TeamLinks />
    <div class="teams-heading mt-5 mb-7 flex flex-wrap items-center justify-between gap-4">
      <div>
        <h1>{{ mine ? '我的队伍' : '找队友' }}</h1>
        <p class="mt-2 text-muted">
          {{ mine ? '管理自己创建和加入的队伍。' : '按技能和方向查找队伍。' }}时间均为北京时间。
        </p>
      </div>
      <Button as-child class="rounded-full"
        ><RouterLink to="/teams/new"><Plus aria-hidden="true" />发起招募</RouterLink></Button
      >
    </div>
    <div v-if="!mine" class="team-filter mb-7 grid gap-4">
      <form role="search" class="flex max-w-2xl gap-2" @submit.prevent="filter()">
        <input
          v-model="text"
          class="editor-control"
          aria-label="搜索队伍"
          placeholder="搜索标题、技能或任务"
          maxlength="64"
          type="search"
        />
        <Button variant="secondary" class="shrink-0" type="submit"
          ><Search aria-hidden="true" />搜索</Button
        >
      </form>
      <div class="flex flex-wrap gap-1 sm:gap-3">
        <Button
          v-for="(name, key) in { '': '全部', ...categories }"
          :key="key"
          :variant="category === key ? 'secondary' : 'ghost'"
          :aria-pressed="category === key"
          size="sm"
          class="rounded-full px-3"
          @click="filter(key)"
          >{{ name }}</Button
        >
      </div>
      <div v-if="keyword" class="flex flex-wrap items-center gap-3 text-sm text-muted">
        <span class="wrap-anywhere">备赛关键词 · {{ keyword }}</span
        ><button class="min-h-11 text-action" @click="filter(category, '')">清空关键词</button>
      </div>
    </div>
    <StatePanel
      v-if="problem"
      kind="error"
      title="无法加载队伍"
      :description="problem"
      :retry="load"
    />
    <StatePanel v-else-if="loading" kind="loading" title="正在查找队伍…" />
    <div
      v-else-if="rows.length"
      class="team-results grid items-stretch gap-5 sm:grid-cols-2 lg:grid-cols-3"
    >
      <SwipeDeck label="队伍列表">
        <TeamCard data-slide="" v-for="team in rows" :team="team" :mine="mine" :key="team.id"
      /></SwipeDeck>
    </div>
    <StatePanel
      v-else
      class="sheet"
      kind="empty"
      :title="mine ? '还没有加入队伍' : '暂时没有符合条件的队伍'"
    >
      <Button v-if="category || keyword" variant="outline" @click="filter('', '')">清空筛选</Button>
      <Button as-child variant="outline"
        ><RouterLink :to="mine ? '/teams' : '/teams/new'">{{
          mine ? '浏览招募' : '发起招募'
        }}</RouterLink></Button
      >
    </StatePanel>
    <Pager v-model="page" class="mt-5" :more="more" />
  </div>
</template>
<style scoped>
@media (max-width: 639px) {
  .teams-index {
    padding-block: 6px 12px;
  }
  .teams-heading {
    margin: 8px 0 15px;
    gap: 6px;
  }
  .teams-heading h1 {
    font-size: 25px;
  }
  .teams-heading p {
    font-size: 13px;
    margin-top: 4px;
  }
  .teams-heading > div {
    display: contents;
  }
  .teams-heading p {
    order: 3;
    width: 100%;
    margin: 0;
  }
  .teams-heading a {
    padding-inline: 14px;
    font-size: 14px;
  }
  .team-filter {
    gap: 8px;
    margin-bottom: 12px;
  }
  .team-filter form button {
    padding-inline: 14px;
  }
  .team-filter > div {
    flex-wrap: nowrap;
    gap: 2px;
  }
  .team-filter > div button {
    padding-inline: clamp(7px, 2.4vw, 12px);
    flex-shrink: 0;
  }
  .team-results {
    display: block;
  }
  .team-results :deep([data-slide]) {
    padding: 20px;
    gap: 18px;
  }
}
</style>
