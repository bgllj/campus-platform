<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ArrowUpRight, Search, Plus, RotateCcw } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import SwipeDeck from '@/components/SwipeDeck.vue'
import ToolCard from '@/components/tools/ToolCard.vue'
import ToolLinks from '@/components/tools/ToolLinks.vue'
import Pager from '@/components/teams/TeamPager.vue'
import { useList } from '@/lib/collection'
import { useResource } from '@/lib/club'
import { type ToolModule, toolQuery, type Card } from '@/lib/tools'
import artwork from '@/assets/tool.svg'
const route = useRoute(),
  router = useRouter()
const keyword = computed(() =>
  typeof route.query.q === 'string' ? route.query.q.trim().slice(0, 64) : '',
)
const {
  data: modules,
  error: moduleError,
  load: reloadModules,
} = useResource<ToolModule[]>('/api/v1/tool-modules')
const category = computed(() =>
  typeof route.query.category === 'string' ? route.query.category : '',
)
const selected = computed(() => modules.value?.find((m) => m.code === category.value))
const missing = computed(() => !!category.value && !!modules.value && !selected.value)
const choices = ref<HTMLElement>()
watch(
  [category, modules],
  () => {
    const holder = choices.value
    const button = holder?.querySelector<HTMLElement>('[aria-pressed="true"]')
    if (holder && button && holder.scrollWidth > holder.clientWidth) {
      holder.scrollLeft = button.offsetLeft - (holder.clientWidth - button.clientWidth) / 2
    }
  },
  { flush: 'post' },
)
const text = ref(keyword.value)
watch(keyword, (v) => (text.value = v))
function filter(cat = category.value, q = text.value.trim(), p = 1) {
  text.value = q
  void router.push({
    path: '/tools',
    query: { category: cat || undefined, q: q || undefined, page: p === 1 ? undefined : p },
  })
}
const page = computed({
  get: () => Math.max(1, Math.min(100000, parseInt(String(route.query.page)) || 1)),
  set: (p) => filter(category.value, keyword.value, p),
})
const path = computed(() =>
  category.value && !selected.value
    ? null
    : toolQuery(keyword.value, category.value, page.value, modules.value ?? []),
)
const { rows, loading, problem, more, load } = useList<Card>(() => path.value)
</script>
<template>
  <div class="wrap library">
    <ToolLinks />
    <header class="shelf">
      <div class="flex items-center gap-3 sm:gap-5">
        <img :src="artwork" alt="" width="68" height="68" />
        <div>
          <h1>找工具</h1>
          <p class="mt-1 text-muted">从调试接口到协作写作，按用途挑选。</p>
        </div>
      </div>
      <Button as-child class="rounded-full shrink-0 max-sm:px-3 max-sm:text-sm"
        ><RouterLink to="/tools/new"><Plus aria-hidden="true" />推荐工具</RouterLink></Button
      >
    </header>
    <div class="filters">
      <form role="search" class="search" @submit.prevent="filter()">
        <Search aria-hidden="true" class="text-muted size-5 shrink-0" />
        <input
          class="min-w-0 grow"
          type="search"
          aria-label="搜索工具"
          placeholder="搜索名称、用途或标签"
          v-model="text"
          maxlength="64"
        />
        <Button
          type="submit"
          class="rounded-xl shrink-0 whitespace-nowrap"
          variant="secondary"
          size="sm"
          >搜索</Button
        >
      </form>
      <div ref="choices" class="choices" role="group" aria-label="工具分类">
        <button type="button" :aria-pressed="!category" @click="filter('')">全部</button>
        <button
          v-for="m in modules"
          :key="m.code"
          type="button"
          :aria-pressed="category === m.code"
          @click="filter(m.code)"
        >
          {{ m.name }}
        </button>
      </div>
    </div>
    <div
      v-if="(keyword || category) && !missing && (rows.length || selected?.description)"
      class="flex gap-2 items-center justify-between mb-3 text-sm text-muted"
    >
      <p class="wrap-anywhere">
        {{ selected?.name ?? '所有分类' }}{{ keyword ? ' · ' + keyword : ''
        }}<span v-if="selected?.description" class="block mt-1 text-sm">{{
          selected.description
        }}</span>
      </p>
      <button
        class="inline-flex min-h-11 shrink-0 items-center gap-2 text-action"
        @click="filter('', '')"
      >
        <RotateCcw class="size-4" aria-hidden="true" />清空筛选
      </button>
    </div>
    <StatePanel
      v-if="moduleError"
      kind="error"
      title="工具分类加载失败"
      :description="moduleError"
      :retry="reloadModules"
    />
    <StatePanel v-else-if="!modules" kind="loading" title="正在加载工具分类…" />
    <StatePanel
      v-else-if="missing"
      kind="missing"
      title="此工具模块暂不可用"
      description="该模块可能已停用或删除。"
    >
      <Button variant="outline" @click="filter('')">查看全部分类</Button>
    </StatePanel>
    <StatePanel
      v-else-if="problem"
      kind="error"
      title="工具目录暂时加载失败"
      :description="problem"
      :retry="load"
    />
    <StatePanel v-else-if="loading" kind="loading" title="正在查找工具…" />
    <template v-else-if="rows.length && path">
      <SwipeDeck label="工具列表" :key="path">
        <div class="cards grid sm:grid-cols-2 lg:grid-cols-3 gap-5">
          <ToolCard v-for="item in rows" :key="item.id" data-slide="" :item="item" />
        </div>
      </SwipeDeck>
    </template>
    <StatePanel
      v-else
      class="sheet"
      kind="empty"
      :title="keyword || category || page > 1 ? '暂时没有符合条件的工具' : '还没有收录工具'"
      :description="
        keyword || category
          ? '换个关键词或分类试试。'
          : '分享你用过的工具，协会核验后会在这里展示。'
      "
    >
      <div class="flex flex-wrap gap-2 justify-center">
        <Button
          v-if="(keyword || category || page > 1) && !selected?.description"
          variant="outline"
          @click="filter('', '')"
          >清空筛选</Button
        >
        <Button as-child variant="link"
          ><RouterLink to="/tools/new">推荐一款工具<ArrowUpRight aria-hidden="true" /></RouterLink
        ></Button>
      </div>
    </StatePanel>
    <Pager v-if="!moduleError && !missing && !problem" v-model="page" :more="more" class="mt-6" />
  </div>
</template>
<style scoped>
.library {
  padding-block: 26px 56px;
}
.shelf,
.filters {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}
.shelf {
  margin: 24px 0 32px;
}
.shelf h1 {
  font-size: clamp(28px, 3vw, 40px);
  line-height: 1.2;
}
.filters {
  padding-bottom: 25px;
  border-bottom: 1px solid var(--color-line);
  margin-bottom: 24px;
  flex-wrap: wrap;
}
.search {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 5px 5px 5px 18px;
  flex: 1 1 350px;
  max-width: 560px;
  border-radius: 17px;
  background: #f6f8fc;
  border: 1px solid #dfe5f1;
}
.search input {
  height: 44px;
  background: transparent;
  outline: 0;
}
.search input::placeholder {
  color: var(--color-muted);
}
.search:focus-within {
  box-shadow: 0 0 0 3px #385ce929;
  border-color: var(--color-action);
}
.choices {
  display: flex;
  position: relative;
  min-width: 0;
  max-width: 100%;
  overflow-x: auto;
  overscroll-behavior-inline: contain;
  scrollbar-width: thin;
  gap: 4px;
  align-items: center;
}
.choices button {
  white-space: nowrap;
  flex-shrink: 0;
  min-height: 44px;
  border-radius: 12px;
  font-size: 15px;
  padding-inline: 16px;
  color: var(--color-muted);
  font-weight: 550;
}
.choices button:hover {
  background: var(--color-paper);
}
.choices [aria-pressed='true'] {
  background: #eaf0ff;
  color: var(--color-action);
}
@media (max-width: 940px) {
  .filters {
    align-items: flex-start;
    flex-direction: column;
  }
  .search {
    width: 100%;
    flex: auto;
  }
}
@media (max-width: 639px) {
  .library {
    padding-block: 8px 18px;
  }
  .cards {
    display: contents;
  }
  .shelf {
    margin: 8px 0 18px;
    gap: 5px;
  }
  .shelf img {
    width: 42px;
  }
  .shelf p {
    display: none;
  }
  .filters {
    gap: 9px;
    padding-bottom: 0;
    border-bottom: 0;
    margin-bottom: 12px;
  }
  .search {
    padding-left: 12px;
    gap: 8px;
  }
  .search input {
    font-size: 16px;
  }
  .choices {
    width: 100%;
    justify-content: space-between;
  }
  .choices button {
    flex: 1 0 auto;
    font-size: clamp(13px, 3.8vw, 15px);
    padding-inline: 7px;
  }
  .filters + div {
    margin-bottom: 5px;
  }
}
@media (max-width: 639px) and (max-height: 700px) {
  .library {
    padding-top: 0;
  }
  .shelf {
    margin: 2px 0 10px;
  }
  .filters {
    gap: 4px;
    margin-bottom: 6px;
  }
}
</style>
