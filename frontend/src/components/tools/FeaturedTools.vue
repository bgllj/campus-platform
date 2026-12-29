<script setup lang="ts">
import { ArrowRight } from '@lucide/vue'
import { useList } from '@/lib/collection'
import type { Card } from '@/lib/tools'
import ToolCard from './ToolCard.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
const { rows, loading, problem, load } = useList<Card>(
  () => '/api/v1/tools?featured=true&page_size=3',
)
</script>
<template>
  <section class="wrap mb-10 featured" aria-labelledby="featured-tools">
    <div class="heading mb-3 flex items-center justify-between gap-4">
      <h2 class="section-title" id="featured-tools">推荐工具</h2>
      <RouterLink
        to="/tools"
        class="inline-flex min-h-11 items-center gap-2 text-sm font-semibold text-action"
        >浏览全部工具<ArrowRight class="size-4" aria-hidden="true"
      /></RouterLink>
    </div>
    <StatePanel
      v-if="problem"
      data-slide="推荐工具"
      kind="error"
      title="推荐工具暂时加载失败"
      :description="problem"
      :retry="load"
    />
    <p v-else-if="loading" data-slide="推荐工具" role="status">正在加载推荐工具…</p>
    <div v-else-if="rows.length" class="cards grid md:grid-cols-3 gap-4">
      <ToolCard v-for="item in rows" :item="item" :key="item.id" data-slide="推荐工具" preview />
    </div>
    <div
      v-else
      data-slide="推荐工具"
      class="sheet flex items-center justify-between flex-wrap gap-2 py-4 px-6"
    >
      <p class="text-muted">暂时没有推荐工具。</p>
      <RouterLink
        to="/tools"
        class="inline-flex items-center min-h-11 text-action font-semibold sm:hidden"
        >浏览全部工具 →</RouterLink
      >
      <RouterLink
        to="/tools/new"
        class="hidden min-h-11 items-center font-semibold text-action sm:inline-flex"
        >推荐一款工具</RouterLink
      >
    </div>
  </section>
</template>
<style scoped>
@media (max-width: 639px) {
  .featured,
  .cards {
    display: contents;
  }
  .heading {
    display: none;
  }
}
</style>
