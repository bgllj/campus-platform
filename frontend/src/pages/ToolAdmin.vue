<script setup lang="ts">
import { ref } from 'vue'
import { RefreshCw } from '@lucide/vue'
import ToolLinks from '@/components/tools/ToolLinks.vue'
import PublicationEditor from '@/components/tools/PublicationEditor.vue'
import IssueEditor from '@/components/tools/IssueEditor.vue'
import SwipeDeck from '@/components/SwipeDeck.vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import Pager from '@/components/teams/TeamPager.vue'
import { useList } from '@/lib/collection'
import { beijing } from '@/lib/club'
import type { Tool, Proposal, Issue } from '@/lib/tools'
const tabs = { 'tool-submissions': '待审投稿', tools: '已收录', 'tool-feedback': '失效反馈' }
type Tab = keyof typeof tabs
const tab = ref<Tab>('tool-submissions'),
  page = ref(1),
  editing = ref(''),
  message = ref('')
const { loading, rows, more, problem, load } = useList<Tool | Proposal | Issue>(
  () => `/api/v1/admin/${tab.value}?page=${page.value}`,
)
function select(key: Tab) {
  tab.value = key
  editing.value = ''
  message.value = ''
  page.value = 1
}
function done(result: string) {
  message.value = result
  editing.value = ''
  if (page.value > 1 && rows.value.length === 1 && !more.value && tab.value !== 'tools')
    page.value--
  else void load()
}
function toggle(id: string) {
  editing.value = editing.value === id ? '' : id
  message.value = ''
}
function refresh() {
  editing.value = ''
  message.value = ''
  void load()
}
</script>
<template>
  <div class="wrap admin py-3 sm:py-9">
    <ToolLinks />
    <div class="flex items-center justify-between my-4">
      <h1 class="text-2xl sm:text-3xl">工具管理</h1>
      <Button variant="ghost" size="icon" aria-label="刷新工具队列" @click="refresh"
        ><RefreshCw aria-hidden="true"
      /></Button>
    </div>
    <div class="flex flex-wrap gap-1 mb-4" role="group" aria-label="管理范围">
      <Button
        v-for="(label, key) in tabs"
        :key="key"
        :aria-pressed="key === tab"
        size="sm"
        class="max-sm:px-3"
        :variant="key === tab ? 'secondary' : 'ghost'"
        @click="select(key)"
        >{{ label }}</Button
      >
    </div>
    <FeedbackNote v-if="message" :message="message" class="mb-4" />
    <StatePanel
      v-if="problem"
      kind="error"
      title="队列加载失败"
      :description="problem"
      :retry="load"
    />
    <StatePanel v-else-if="loading" kind="loading" title="正在读取工具…" />
    <StatePanel
      v-else-if="!rows.length"
      kind="empty"
      title="当前没有可处理的记录"
      description="自己的待审内容请前往「我的投稿」查看。"
    />
    <SwipeDeck v-else :label="tabs[tab]" :key="tab + page">
      <div class="records grid gap-4">
        <article
          v-for="item in rows"
          data-slide=""
          :key="item.id"
          class="sheet p-4 sm:p-6 min-w-0 wrap-anywhere"
        >
          <h2 class="text-xl">{{ item.name }}</h2>
          <p class="mt-1 text-sm text-muted">
            第 {{ item.version }} 版 ·
            {{
              beijing(
                'checked_at' in item
                  ? item.checked_at
                  : 'updated_at' in item
                    ? item.updated_at
                    : item.created_at,
              )
            }}
          </p>
          <IssueEditor v-if="'problem' in item" :item="item" @done="done" />
          <template v-else>
            <p class="mt-3 select-all text-sm text-muted">{{ item.url }}</p>
            <template v-if="'experience' in item">
              <p class="mt-3 whitespace-pre-line">{{ item.experience }}</p>
              <p v-if="item.duplicate" class="mt-2 text-destructive">
                {{
                  item.tool_id
                    ? '同一地址已经收录，请退回重复投稿。'
                    : '其他待审稿中存在相同地址，请核对。'
                }}
              </p>
            </template>
            <p v-else class="mt-3">
              {{ item.module_name }} · {{ !item.module_enabled ? '模块已停用 · ' : '' }}
              {{ item.exempt ? '免审发布' : '审核收录' }} · {{ item.listed ? '已上架' : '已下架'
              }}{{ item.featured_rank ? ' · 首页第 ' + item.featured_rank + ' 位' : '' }} ·
              {{ item.fee }}
            </p>
            <Button variant="outline" class="mt-4" @click="toggle(item.id)">{{
              editing === item.id ? '收起' : 'experience' in item ? '审核投稿' : '维护工具'
            }}</Button>
            <PublicationEditor v-if="editing === item.id" :item="item" @done="done" />
          </template>
        </article>
      </div>
    </SwipeDeck>
    <Pager v-model="page" :more="more" class="mt-5" />
  </div>
</template>
<style scoped>
.admin {
  max-width: 850px;
}
@media (max-width: 639px) {
  .records {
    display: contents;
  }
}
</style>
