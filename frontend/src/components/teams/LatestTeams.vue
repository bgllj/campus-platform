<script setup lang="ts">
import { ArrowRight } from '@lucide/vue'
import { useList, type Team } from '@/lib/teams'
import StatePanel from '@/components/ui/StatePanel.vue'
import TeamCard from './TeamCard.vue'
const { rows, loading, problem, load } = useList<Team>(() => '/api/v1/teams?page_size=3', true)
</script>
<template>
  <section class="wrap mb-10 latest" aria-labelledby="latest-teams">
    <div class="mb-3 flex items-center justify-between gap-4">
      <h2 class="section-title" id="latest-teams">最新招募</h2>
      <RouterLink
        to="/teams"
        class="inline-flex min-h-11 items-center gap-2 text-sm font-semibold text-action"
        >查看全部队伍<ArrowRight class="size-4" aria-hidden="true"
      /></RouterLink>
    </div>
    <StatePanel
      data-slide="最新招募"
      v-if="problem"
      kind="error"
      title="招募暂时加载失败"
      :description="problem"
      :retry="load"
    />
    <p data-slide="最新招募" v-else-if="loading" role="status">正在加载招募…</p>
    <div v-else-if="rows.length" class="team-cards grid gap-4 md:grid-cols-3">
      <TeamCard data-slide="最新招募" preview v-for="t in rows" :key="t.id" :team="t" />
    </div>
    <div
      v-else
      data-slide="最新招募"
      class="sheet flex flex-wrap items-center justify-between gap-3 px-6 py-4"
    >
      <p class="text-muted">暂时没有开放的队伍。</p>
      <RouterLink
        to="/teams/new"
        class="inline-flex min-h-11 items-center font-semibold text-action"
        >发起招募</RouterLink
      >
    </div>
  </section>
</template>
<style scoped>
@media (max-width: 639px) {
  .latest,
  .team-cards {
    display: contents;
  }
  .latest > div:first-child {
    display: none;
  }
}
</style>
