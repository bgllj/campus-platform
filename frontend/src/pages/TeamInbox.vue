<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import {
  useList,
  useTeamWrite,
  decision,
  type Application,
  type Notice,
  type Case,
} from '@/lib/teams'
import { beijing } from '@/lib/club'
import { Button } from '@/components/ui/button'
import SwipeDeck from '@/components/SwipeDeck.vue'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import Pager from '@/components/teams/TeamPager.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { useChat } from '@/lib/chat'
import { readData } from '@/lib/api'
const chat = useChat()
const chatReports = ref<{ id: string; kind: string; outcome: string | null; created_at: string }[]>(
  [],
)
const chatIssue = ref(false)
const route = useRoute()
const notices = route.name === 'notifications',
  apps = route.name === 'applications'
const page = ref(1),
  cursors = ref<string[]>([])
const cursor = computed(() => cursors.value.at(-1))
const labels: Record<string, string> = {
  application: '收到新的入队申请',
  approved: '入队申请已通过',
  rejected: '入队申请未通过',
  expired: '招募已截止，申请已过期',
  cancelled: '招募已停止，申请已取消',
  captain: '你已成为队长',
  removed: '你已被移出队伍',
  dissolved: '队伍已解散',
  reviewed: '招募审核通过',
  unlisted: '招募已下架',
}
const { rows, more, problem, loading, load } = useList<Application | Notice | Case>(() =>
  notices
    ? `/api/v1/notifications${cursor.value ? '?before=' + cursor.value : ''}`
    : apps
      ? `/api/v1/me/applications?page=${page.value}`
      : `/api/v1/me/reports?page=${page.value}`,
)
const { busy, save, problem: failure, message } = useTeamWrite()
async function withdraw(a: Application) {
  if (!confirm('确认撤回这份申请？')) return
  if (await save(`/api/v1/applications/${a.id}/withdraw`, { version: a.version })) {
    message.value = '申请已撤回。'
    await load()
  }
}
async function read(n: Notice) {
  if (await save(`/api/v1/notifications/${n.id}/read`, {}, 'PUT')) await load()
}
watch(
  () => chat.notifications,
  () => {
    if (notices) void load()
  },
)
async function loadReports() {
  if (!apps && !notices) {
    try {
      chatReports.value = (await readData('/api/v1/me/chat-reports')) as typeof chatReports.value
      chatIssue.value = false
    } catch {
      chatIssue.value = true
    }
  }
}
onMounted(loadReports)
function older() {
  const last = rows.value.at(-1)
  if (last) cursors.value.push(last.id)
}
</script>
<template>
  <div class="wrap page-section max-w-3xl inbox">
    <TeamLinks />
    <h1 class="mt-2 mb-4 sm:mt-5 sm:mb-7">{{ route.meta.title }}</h1>
    <FeedbackNote :problem="failure" :message="message" />
    <StatePanel v-if="chatIssue" kind="error" title="群消息举报暂时加载失败" :retry="loadReports" />
    <section v-if="chatReports.length" class="grid gap-3 mb-4">
      <h2>群消息举报</h2>
      <SwipeDeck label="群消息举报">
        <article data-slide="" class="sheet editor-box" v-for="item in chatReports" :key="item.id">
          <p>{{ beijing(item.created_at) }} · {{ item.outcome ?? '等待处理' }}</p>
          <p class="text-sm text-muted wrap-anywhere">举报编号 · {{ item.id }}</p>
        </article>
      </SwipeDeck>
    </section>
    <StatePanel v-if="problem" kind="error" :title="problem" :retry="load" />
    <StatePanel v-else-if="loading" kind="loading" title="正在加载…" />
    <StatePanel
      v-else-if="!rows.length"
      class="sheet"
      kind="empty"
      :title="
        notices
          ? '暂无通知'
          : apps
            ? '还没有提交申请'
            : chatReports.length
              ? '暂无其他举报'
              : '暂无举报记录'
      "
    />
    <div v-else class="grid gap-4">
      <component
        :is="notices ? 'div' : SwipeDeck"
        :class="{ contents: notices }"
        :label="notices ? undefined : apps ? '申请记录' : '举报记录'"
      >
        <article
          :data-slide="notices ? undefined : ''"
          v-for="item in rows"
          :key="item.id"
          class="sheet editor-box grid gap-3 wrap-anywhere"
        >
          <template v-if="'kind' in item">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <h2 class="text-lg">{{ labels[item.kind] ?? '队伍状态更新' }}</h2>
              <span class="text-sm" :class="item.seen ? 'text-muted' : 'text-action'">{{
                item.seen ? '已读' : '未读'
              }}</span>
            </div>
            <span v-if="['removed', 'dissolved', 'cancelled'].includes(item.kind)">{{
              item.title
            }}</span>
            <RouterLink
              v-else
              class="text-action"
              :to="
                '/teams/' +
                item.team_id +
                (['application', 'approved', 'captain'].includes(item.kind) ? '#apply' : '')
              "
              >{{ item.title }}</RouterLink
            >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <time class="text-sm text-muted">{{ beijing(item.created_at) }}</time>
              <Button
                v-if="!item.seen"
                size="sm"
                variant="outline"
                :disabled="busy"
                @click="read(item)"
                >标为已读</Button
              >
            </div>
          </template>
          <template v-else-if="'intro' in item">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <h2 class="text-lg">
                <RouterLink class="text-action" :to="'/teams/' + item.team_id">{{
                  item.title
                }}</RouterLink>
              </h2>
              <span class="badge">{{ decision[item.state] }}</span>
            </div>
            <p>介绍 · {{ item.intro }}</p>
            <p>技能 · {{ item.skills }}</p>
            <p>理由 · {{ item.reason }}</p>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <time class="text-sm text-muted">{{ beijing(item.created_at) }}</time>
              <Button
                v-if="item.state === 'pending'"
                size="sm"
                variant="outline"
                :disabled="busy"
                @click="withdraw(item)"
                >撤回申请</Button
              >
            </div>
          </template>
          <template v-else>
            <h2 class="text-lg">
              {{ item.comment_id ? '违规评论' : '违规招募' }} · {{ item.explanation }}
            </h2>
            <p>{{ item.outcome ?? '等待处理' }}</p>
            <p class="text-sm text-muted">举报编号 · {{ item.id }}</p>
          </template>
        </article>
      </component>
    </div>
    <Pager v-if="!notices" class="mt-5" v-model="page" :more="more" />
    <div v-else-if="cursors.length || more" class="mt-5 flex justify-center gap-3">
      <Button variant="outline" :disabled="!cursors.length" @click="cursors.pop()">较新通知</Button>
      <Button variant="outline" :disabled="!more" @click="older">更早通知</Button>
    </div>
  </div>
</template>
