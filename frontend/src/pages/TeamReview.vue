<script setup lang="ts">
import { ref, reactive } from 'vue'
import {
  useList,
  useTeamWrite,
  reviews,
  categories,
  states,
  type Team,
  type Case,
} from '@/lib/teams'
import { beijing } from '@/lib/club'
import { Button } from '@/components/ui/button'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import Pager from '@/components/teams/TeamPager.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
const reports = ref(false),
  page = ref(1)
const { rows, more, problem, loading, load } = useList<Case | Team>(() =>
  reports.value
    ? `/api/v1/admin/reports?page=${page.value}`
    : `/api/v1/admin/recruitments?page=${page.value}`,
)
const { save, busy, problem: failure, message } = useTeamWrite()
const reasons = reactive<Record<string, string>>({})
const current = ref('')
function show(cases: boolean) {
  reports.value = cases
  page.value = 1
  failure.value = ''
  message.value = ''
}
async function review(item: Case | Team, action: 'approve' | 'remove' | 'dismiss') {
  const reason = reasons[item.id]?.trim()
  current.value = item.id
  message.value = ''
  if (!reason) {
    failure.value = '请填写处理理由。'
    return
  }
  if (action === 'remove' && !confirm('确认下架这项内容？')) return
  const saved =
    'title' in item
      ? await save(`/api/v1/admin/recruitments/${item.id}/reviews`, {
          action,
          reason,
          revision: item.revision,
          version: item.version,
        })
      : await save(`/api/v1/admin/reports/${item.id}/resolution`, { action, reason })
  if (!saved) return
  delete reasons[item.id]
  message.value = '处理结果已保存并记录审计。'
  await load()
  if (!rows.value.length && !problem.value && page.value > 1) page.value--
}
</script>
<template>
  <div class="wrap page-section max-w-3xl">
    <TeamLinks />
    <h1 class="mt-5 mb-3">组队审核</h1>
    <p class="text-muted">
      待审核的招募优先显示。与本人有关的内容由其他管理员处理。请勿在理由中填写个人信息。
    </p>
    <div class="my-5 flex flex-wrap gap-2">
      <Button
        :variant="!reports ? 'secondary' : 'ghost'"
        :aria-pressed="!reports"
        :disabled="busy"
        @click="show(false)"
        >招募后审</Button
      >
      <Button
        :variant="reports ? 'secondary' : 'ghost'"
        :aria-pressed="reports"
        :disabled="busy"
        @click="show(true)"
        >待处理举报</Button
      >
      <Button variant="ghost" :disabled="busy" @click="load">刷新</Button>
    </div>
    <FeedbackNote :message="message" />
    <StatePanel v-if="problem" kind="error" :title="problem" :retry="load" />
    <StatePanel v-else-if="loading" kind="loading" title="正在加载…" />
    <StatePanel v-else-if="!rows.length" kind="empty" title="暂无相关内容" />
    <article
      v-for="item in rows"
      :key="item.id"
      class="sheet editor-box my-5 grid gap-3 wrap-anywhere"
    >
      <template v-if="'title' in item">
        <h2>{{ item.title }}</h2>
        <strong class="text-action"
          >{{ reviews[item.review] }} · 第 {{ item.revision }} 版 · {{ states[item.state] }}</strong
        >
        <p>
          {{ categories[item.category] }} · 队长 {{ item.captain }} · {{ item.member_count }} /
          {{ item.capacity }} 人 · {{ beijing(item.deadline) }} 截止
        </p>
        <p>所需技能 · {{ item.skills }}</p>
        <p class="whitespace-pre-line">任务与分工 · {{ item.tasks }}</p>
        <p>协作时间 · {{ item.schedule }}</p>
        <p v-if="item.removed" class="text-destructive">下架原因 · {{ item.removal_reason }}</p>
      </template>
      <template v-else>
        <h2>{{ item.comment_id ? '评论' : '招募' }}举报 · {{ item.explanation }}</h2>
        <p class="whitespace-pre-line">
          {{ item.excerpt ?? '原内容已变更或不可见，禁止操作新版本。' }}
        </p>
        <RouterLink v-if="item.excerpt" class="text-action" :to="'/teams/' + item.team_id"
          >查看公开招募</RouterLink
        >
      </template>
      <label class="editor-field"
        >处理理由<input class="editor-control" v-model="reasons[item.id]" maxlength="300" required
      /></label>
      <FeedbackNote v-if="current === item.id" :problem="failure" />
      <div class="flex flex-wrap gap-2">
        <template v-if="'title' in item">
          <Button
            v-if="item.review !== 'approved'"
            :disabled="busy"
            @click="review(item, 'approve')"
            >{{ item.removed ? '审核通过并恢复' : '审核通过' }}</Button
          >
          <Button
            v-if="item.review !== 'removed'"
            variant="outline"
            :disabled="busy"
            @click="review(item, 'remove')"
            >下架招募</Button
          >
        </template>
        <template v-else>
          <Button v-if="item.excerpt" :disabled="busy" @click="review(item, 'remove')"
            >下架被举报内容</Button
          >
          <Button variant="outline" :disabled="busy" @click="review(item, 'dismiss')"
            >不予下架并结案</Button
          >
        </template>
      </div>
    </article>
    <Pager v-model="page" :more="more" />
  </div>
</template>
