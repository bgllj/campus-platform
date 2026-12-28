<script setup lang="ts">
import { ref, nextTick } from 'vue'
import { ThumbsUp } from '@lucide/vue'
import { useAccount } from '@/lib/account'
import { beijing } from '@/lib/club'
import { useList, useTeamWrite, type Post, type Team, warning, risky } from '@/lib/teams'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import Pager from './TeamPager.vue'
import ReportButton from './ReportButton.vue'
const props = defineProps<{ team: Team; captain: boolean }>()
const account = useAccount()
const page = ref(1),
  childPage = ref(1),
  expanded = ref(''),
  body = ref(''),
  target = ref<Post>(),
  input = ref<HTMLTextAreaElement>()
const roots = useList<Post>(() => `/api/v1/teams/${props.team.id}/comments?page=${page.value}`)
const replies = useList<Post>(() =>
  expanded.value
    ? `/api/v1/teams/${props.team.id}/comments?root_id=${expanded.value}&page=${childPage.value}`
    : null,
)
const { busy, problem, save, message } = useTeamWrite()
function toggle(id: string) {
  childPage.value = 1
  expanded.value = expanded.value === id ? '' : id
}
function reply(p: Post) {
  target.value = p
  input.value?.focus()
}
async function submit() {
  if (!body.value.trim() || risky(body.value)) {
    problem.value = risky(body.value) ? warning : '请填写评论。'
    return
  }
  const id = await save(
    `/api/v1/teams/${props.team.id}/comments`,
    { body: body.value, reply_to: target.value?.id },
    'POST',
    true,
  )
  if (!id) return
  const root = target.value?.root_id ?? target.value?.id
  message.value = '已发表。'
  target.value = undefined
  body.value = ''
  if (!root) page.value = 1
  expanded.value = root ?? ''
  childPage.value = 1
  await nextTick()
  await Promise.all([roots.load(), replies.load()])
}
async function change(p: Post, action: 'like' | 'pin' | 'delete') {
  if (action === 'delete' && !confirm('删除这条评论？已发表的回复将保留。')) return
  const url = `/api/v1/comments/${p.id}` as const
  const id =
    action === 'delete'
      ? await save(url, {}, 'DELETE')
      : action === 'like'
        ? await save(`${url}/like`, {}, p.liked ? 'DELETE' : 'PUT')
        : await save(`${url}/pin`, { pinned: !p.pinned }, 'PUT')
  if (!id) return
  if (action === 'delete' && target.value?.id === p.id) target.value = undefined
  if (action === 'pin') page.value = 1
  await Promise.all([roots.load(), replies.load()])
}
</script>
<template>
  <section class="sheet editor-box grid gap-4" aria-labelledby="discussion">
    <h2 id="discussion">公开讨论</h2>
    <form v-if="account.profile" @submit.prevent="submit" class="grid gap-3">
      <div v-if="target" class="flex items-center gap-3 text-sm">
        回复 {{ target.nickname }}
        <button class="min-h-11 text-action" type="button" @click="target = undefined">
          取消回复
        </button>
      </div>
      <textarea
        ref="input"
        aria-label="评论内容"
        v-model="body"
        required
        rows="3"
        maxlength="1000"
        class="editor-control"
        placeholder="想了解什么？在这里提问或交流。"
      />
      <div class="flex flex-wrap items-center justify-between gap-2">
        <p class="text-sm" :class="risky(body) ? 'text-destructive' : 'text-muted'">
          {{ warning }}
        </p>
        <Button type="submit" :disabled="busy">{{ target ? '发表回复' : '发表评论' }}</Button>
      </div>
      <FeedbackNote :problem="problem" :message="message" />
    </form>
    <RouterLink
      v-else
      class="inline-flex min-h-11 items-center text-action"
      :to="{ path: '/login', query: { next: '/teams/' + team.id + '#discussion' } }"
      >登录后参与讨论</RouterLink
    >
    <StatePanel
      v-if="roots.problem.value"
      kind="error"
      :title="roots.problem.value"
      :retry="roots.load"
    />
    <p v-else-if="roots.loading.value" role="status">加载评论…</p>
    <p v-else-if="!roots.rows.value.length" class="text-muted">还没有评论。</p>
    <article v-for="root in roots.rows.value" :key="root.id" class="border-t border-line pt-4">
      <div
        v-for="p in expanded === root.id ? [root, ...replies.rows.value] : [root]"
        :key="p.id"
        :class="p.root_id ? 'ml-4 border-l border-line pl-4 sm:ml-9' : ''"
      >
        <div v-if="p.body" class="flex flex-wrap items-center gap-3 text-sm">
          <strong>{{ p.nickname }}</strong><span v-if="p.pinned" class="badge text-action"
            >已置顶</span
          >
          <span v-if="p.replying_to" class="text-muted">回复 {{ p.replying_to }}</span>
          <time class="text-muted">{{ beijing(p.created_at) }}</time>
        </div>
        <p class="mt-2 whitespace-pre-line" :class="!p.body ? 'text-muted' : ''">
          {{ p.body ?? '此评论已删除或隐藏' }}
        </p>
        <div class="flex flex-wrap items-center gap-x-4 text-sm text-muted">
          <template v-if="p.body && account.profile">
            <button
              type="button"
              class="inline-flex min-h-11 items-center gap-1"
              :class="p.liked ? 'text-action' : ''"
              :disabled="busy"
              :aria-pressed="p.liked"
              @click="change(p, 'like')"
            >
              <ThumbsUp class="size-4" aria-hidden="true" />{{ p.liked ? '取消点赞' : '点赞' }}
              {{ p.likes }}
            </button>
            <button class="min-h-11" @click="reply(p)">回复</button>
            <button
              v-if="captain && !p.root_id"
              class="min-h-11"
              :disabled="busy"
              @click="change(p, 'pin')"
            >
              {{ p.pinned ? '取消置顶' : '置顶' }}
            </button>
            <button v-if="p.mine" class="min-h-11" :disabled="busy" @click="change(p, 'delete')">
              删除
            </button>
            <ReportButton v-else :team-id="team.id" :revision="team.revision" :comment-id="p.id" />
          </template>
          <span v-else-if="p.body">赞 {{ p.likes }}</span>
          <button
            class="min-h-11 text-action"
            v-if="p.replies"
            :aria-expanded="expanded === p.id"
            @click="toggle(p.id)"
          >
            {{ expanded === p.id ? '收起回复' : '查看 ' + p.replies + ' 条回复' }}
          </button>
        </div>
      </div>
      <template v-if="expanded === root.id">
        <StatePanel
          v-if="replies.problem.value"
          kind="error"
          :title="replies.problem.value"
          :retry="replies.load"
        />
        <p v-if="replies.loading.value" role="status">加载回复…</p>
        <Pager v-model="childPage" :more="replies.more.value" />
      </template>
    </article>
    <Pager v-model="page" :more="roots.more.value" />
  </section>
</template>
