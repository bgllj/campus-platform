<script setup lang="ts">
import { ArrowUpRight, Star } from '@lucide/vue'
import ToolIcon from './ToolIcon.vue'
import type { Card } from '@/lib/tools'
defineProps<{ item: Card; preview?: boolean }>()
</script>
<template>
  <article class="sheet tool-card" :class="{ small: preview }" data-light="card">
    <RouterLink class="go" :to="'/tools/' + item.id">
      <div class="top">
        <ToolIcon :name="item.name" :category="item.category" />
        <div class="min-w-0 grow">
          <p class="flex items-center gap-2 text-[13px] text-muted">
            <span class="min-w-0 wrap-anywhere">{{ item.module_name }}</span>
            <span v-if="item.exempt" class="shrink-0">免审发布</span>
            <span
              v-if="item.featured_rank && !preview"
              class="inline-flex items-center gap-1 text-action"
              ><Star class="size-3.5" aria-hidden="true" />推荐</span
            >
          </p>
          <h3 class="mt-1 leading-snug text-xl line-clamp-2">{{ item.name }}</h3>
        </div>
        <ArrowUpRight class="arrow size-5 shrink-0" aria-hidden="true" />
      </div>
      <p class="summary">{{ item.summary }}</p>
      <div v-if="!preview" class="tags">
        <span v-for="tag in item.tags.slice(0, 3)" :key="tag">{{ tag }}</span>
      </div>
      <div class="cost">
        <span>{{ item.fee }}</span>
        <span class="shrink-0 text-muted">{{
          item.requires_login ? '需登录原站' : '无需登录'
        }}</span>
      </div>
    </RouterLink>
    <RouterLink
      v-if="preview"
      to="/tools"
      class="flex items-center text-action text-sm font-semibold min-h-11 px-5 sm:hidden"
      >浏览全部工具 →</RouterLink
    >
  </article>
</template>
<style scoped>
.tool-card {
  min-width: 0;
  display: flex;
  flex-direction: column;
  transition:
    box-shadow 0.22s,
    border-color 0.22s;
  overflow-wrap: anywhere;
  position: relative;
  overflow: hidden;
}
.go {
  flex: 1;
  display: flex;
  flex-direction: column;
  padding: 23px;
  border-radius: inherit;
}
.go:focus-visible {
  outline-offset: -3px;
}
.top,
.cost,
.tags {
  display: flex;
  align-items: center;
  gap: 12px;
}
.arrow {
  color: var(--color-muted);
  transition: transform 0.2s;
}
.summary {
  line-height: 1.75;
  color: #424d66;
  font-size: 15px;
  margin-block: 16px;
}
.tags {
  gap: 6px;
  flex-wrap: wrap;
  margin-bottom: 20px;
}
.tags span {
  font-size: 12px;
  line-height: 1.5;
  border-radius: 6px;
  background: var(--color-paper);
  padding: 4px 8px;
  color: #46536d;
}
.cost {
  justify-content: space-between;
  font-size: 13px;
  border-top: 1px solid var(--color-line);
  margin-top: auto;
  padding-top: 14px;
}
.cost span:first-child {
  color: var(--color-success);
  font-weight: 600;
}
@media (hover: hover) {
  .tool-card:hover {
    border-color: #b3c5ff;
    box-shadow: 0 10px 24px -11px #2848bb29;
  }
  .tool-card:hover h3,
  .tool-card:hover .arrow {
    color: var(--color-action);
  }
  .tool-card:hover .arrow {
    transform: translate(2px, -2px);
  }
}
@media (max-width: 639px) {
  .go {
    padding: 18px;
  }
  .small .go {
    padding-bottom: 0;
  }
  .summary {
    margin-block: 12px;
  }
}
@media (max-width: 639px) and (max-height: 700px) {
  .go {
    padding: 12px;
  }
  .tags {
    margin-bottom: 10px;
  }
  .cost {
    padding-top: 8px;
  }
}
</style>
