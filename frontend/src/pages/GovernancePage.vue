<script setup lang="ts">
import { ref, computed } from 'vue'
import { ShieldCheck, RefreshCw, History, ArrowUpRight } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import SwipeDeck from '@/components/SwipeDeck.vue'
import Pager from '@/components/teams/TeamPager.vue'
import CaseCard from '@/components/governance/CaseCard.vue'
import { useList, useWrite } from '@/lib/collection'
import { beijing } from '@/lib/club'
import { actions, reasons, type Ticket, type Penalty, type LogEntry } from '@/lib/governance'
const tabs = { reports: '待办案件', sanctions: '有效处罚', 'case-events': '审计记录' }
type Tab = keyof typeof tabs
const tab = ref<Tab>('reports'),
  page = ref(1),
  reason = ref<Record<string, string>>({})
const { rows, problem, loading, load, more } = useList<Ticket | Penalty | LogEntry>(
  () => `/api/v1/admin/${tab.value}?page=${page.value}`,
)
const { save, problem: failure, busy, message } = useWrite()
const empty = computed(
  () =>
    ({ reports: '暂无待办案件', sanctions: '暂无有效处罚', 'case-events': '暂无审计记录' })[
      tab.value
    ],
)
function change(t: Tab) {
  tab.value = t
  page.value = 1
  reason.value = {}
  message.value = ''
  failure.value = ''
}
async function done(text: string) {
  message.value = text
  await load()
  if (!problem.value && !rows.value.length && page.value > 1) page.value--
}
async function lift(item: Penalty) {
  const why = reason.value[item.id]?.trim()
  if (!why || !confirm('确认解除这项处罚？已撤销的登录会话不会恢复。')) return
  if (
    await save(`/api/v1/admin/sanctions/${item.id}/revoke`, { version: item.version, reason: why })
  ) {
    delete reason.value[item.id]
    await done('处罚已解除并记录审计。')
  }
}
</script>
<template>
  <div class="wrap py-4 sm:py-10 max-w-4xl">
    <div class="flex items-center justify-between gap-3 mb-4 sm:mb-6">
      <h1 class="flex items-center gap-3 text-2xl sm:text-4xl">
        <ShieldCheck class="size-8 text-action" aria-hidden="true" />反馈与治理
      </h1>
      <Button variant="outline" size="sm" @click="load" :disabled="loading"
        ><RefreshCw class="size-4" aria-hidden="true" />刷新</Button
      >
    </div>
    <div class="flex gap-5 text-sm mb-3 text-action">
      <RouterLink
        v-for="(title, url) in {
          '/admin/teams': '招募审核',
          '/admin/tools': '工具与失效反馈',
          '/admin/club': '协会管理',
        }"
        :key="url"
        :to="url"
        class="inline-flex min-h-11 items-center gap-1"
        >{{ title }}<ArrowUpRight class="size-4 max-sm:hidden" aria-hidden="true"
      /></RouterLink>
    </div>
    <div
      role="group"
      aria-label="治理分区"
      class="grid grid-cols-3 rounded-2xl bg-paper p-1 mb-4 border border-line"
    >
      <button
        v-for="(name, k) in tabs"
        :key="k"
        :aria-pressed="tab === k"
        @click="change(k)"
        class="min-h-11 text-sm font-semibold text-muted rounded-xl aria-pressed:text-action aria-pressed:bg-white aria-pressed:shadow-sm"
      >
        {{ name }}
      </button>
    </div>
    <FeedbackNote :problem="failure" :message="message" />
    <StatePanel v-if="problem" kind="error" :title="problem" :retry="load" />
    <StatePanel v-else-if="loading" kind="loading" title="正在核对权限…" />
    <StatePanel
      v-else-if="!rows.length"
      kind="empty"
      :title="empty"
      description="只显示你有权经办的记录。本人关联案件由其他管理员处理。"
    />
    <SwipeDeck v-else :label="tabs[tab]" :key="tab + page">
      <div
        class="max-sm:contents sm:grid gap-4 items-start"
        :class="{ 'md:grid-cols-2': tab !== 'case-events' }"
      >
        <template v-for="(item, i) in rows" :key="item.id + '-' + item.version + '-' + i">
          <CaseCard v-if="'topic' in item" :item="item" data-slide="" @done="done" />
          <article
            v-else-if="'kind' in item"
            class="sheet editor-box grid gap-3 wrap-anywhere"
            data-slide=""
          >
            <h2 class="text-lg">
              {{ item.subject }} · {{ item.kind === 'mute' ? '禁言' : '封禁' }}
            </h2>
            <p class="text-sm text-muted">
              案件 {{ item.case_id.slice(0, 8) }} · {{ beijing(item.created_at) }}
            </p>
            <p>{{ item.reason }}</p>
            <p class="text-sm text-muted">
              {{
                item.expires_at ? '到期时间 · ' + beijing(item.expires_at) : '人工解除前持续生效'
              }}
            </p>
            <label class="editor-field"
              >解除理由<input
                class="editor-control"
                v-model="reason[item.id]"
                maxlength="300"
                required
            /></label>
            <Button
              variant="outline"
              :disabled="busy || !reason[item.id]?.trim()"
              @click="lift(item)"
              >解除处罚</Button
            >
          </article>
          <article
            v-else
            class="sheet editor-box flex flex-wrap gap-4 justify-between items-center wrap-anywhere"
            data-slide=""
          >
            <div>
              <h2 class="text-lg flex items-center gap-2">
                <History class="size-5 text-action" aria-hidden="true" />{{
                  actions[item.action] ?? item.action
                }}
              </h2>
              <p class="text-sm text-muted mt-2">
                案件 {{ item.id.slice(0, 8) }} · 第 {{ item.version }} 版
              </p>
            </div>
            <div>
              <p>{{ item.actor }} · {{ reasons[item.reason_code] ?? item.reason_code }}</p>
              <p class="text-sm mt-2 text-muted">{{ beijing(item.created_at) }}</p>
            </div>
          </article>
        </template>
      </div>
    </SwipeDeck>
    <Pager v-model="page" :more="more" class="mt-5" />
  </div>
</template>
