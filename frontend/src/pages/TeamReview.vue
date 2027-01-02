<script setup lang="ts">
import { ref, reactive } from 'vue'
import { useList, useTeamWrite, reviews, states, type Team } from '@/lib/teams'
import { beijing } from '@/lib/club'
import { Button } from '@/components/ui/button'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import Pager from '@/components/teams/TeamPager.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
const page = ref(1)
const { rows, more, problem, loading, load } = useList<Team>(
  () => `/api/v1/admin/recruitments?page=${page.value}`,
)
const { save, busy, problem: failure, message } = useTeamWrite()
const reasons = reactive<Record<string, string>>({})
const current = ref('')
async function review(item: Team, action: 'approve' | 'remove') {
  const reason = reasons[item.id]?.trim()
  current.value = item.id
  message.value = ''
  if (!reason) {
    failure.value = '请填写处理理由。'
    return
  }
  if (action === 'remove' && !confirm('确认下架这项内容？')) return
  const saved = await save(`/api/v1/admin/recruitments/${item.id}/reviews`, {
    action,
    reason,
    revision: item.revision,
    version: item.version,
  })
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
      待审核的招募优先显示。请回避本人内容。超级管理员可在本人招募详情逐条确认免审。请勿在理由中填写个人信息。
    </p>
    <div class="my-5 flex flex-wrap gap-2">
      <Button as-child variant="outline"
        ><RouterLink to="/admin/team-modules">组队模块管理</RouterLink></Button
      >
      <Button variant="secondary" aria-pressed="true">招募后审</Button>
      <Button as-child variant="ghost"
        ><RouterLink to="/admin/reports">待处理举报</RouterLink></Button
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
      <h2>{{ item.title }}</h2>
      <strong class="text-action"
        >{{ reviews[item.review] }} · 第 {{ item.revision }} 版 · {{ states[item.state] }}</strong
      >
      <p>
        {{ item.module_name }} · 队长 {{ item.captain }} · {{ item.member_count }} /
        {{ item.capacity }} 人 · {{ beijing(item.deadline) }} {{ item.ride ? '出发' : '截止' }}
      </p>
      <p>{{ item.ride ? '出行方式' : '所需技能' }} · {{ item.skills }}</p>
      <p class="whitespace-pre-line">
        {{ item.ride ? '行程备注' : '任务与分工' }} · {{ item.tasks }}
      </p>
      <p>{{ item.ride ? '人均费用' : '协作时间' }} · {{ item.schedule }}</p>
      <p v-if="item.removed" class="text-destructive">下架原因 · {{ item.removal_reason }}</p>

      <label class="editor-field"
        >处理理由<input class="editor-control" v-model="reasons[item.id]" maxlength="300" required
      /></label>
      <FeedbackNote v-if="current === item.id" :problem="failure" />
      <div class="flex flex-wrap gap-2">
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
      </div>
    </article>
    <Pager v-model="page" :more="more" />
  </div>
</template>
