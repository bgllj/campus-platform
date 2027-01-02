<script setup lang="ts">
import { ref } from 'vue'
import { useRoute } from 'vue-router'
import { Plus, CircleCheck } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import ToolLinks from '@/components/tools/ToolLinks.vue'
import { useAccount } from '@/lib/account'
import PublicationEditor from '@/components/tools/PublicationEditor.vue'
import ProposalForm from '@/components/tools/ProposalForm.vue'
import Pager from '@/components/teams/TeamPager.vue'
import SwipeDeck from '@/components/SwipeDeck.vue'
import { useList } from '@/lib/collection'
import { beijing } from '@/lib/club'
import type { Proposal, Receipt } from '@/lib/tools'
const route = useRoute()
const account = useAccount()
const isNew = route.name === 'tool-new',
  feedback = route.name === 'tool-feedback'
const page = ref(1),
  message = ref(''),
  editing = ref('')
const state = { exempt: '免审发布', pending: '待审核', approved: '已收录', returned: '已退回' }
const { rows, loading, problem, load, more } = useList<Proposal | Receipt>(() =>
  isNew ? null : `/api/v1/me/${feedback ? 'tool-feedback' : 'tool-submissions'}?page=${page.value}`,
)
function sent() {
  message.value = account.isSuper ? '工具已免审发布。' : '已重新提交，等待审核。'
  editing.value = ''
  if (page.value === 1) void load()
  else page.value = 1
}
function toggle(id: string) {
  editing.value = editing.value === id ? '' : id
  message.value = ''
}
</script>
<template>
  <div class="wrap inbox py-3 sm:py-9">
    <ToolLinks />
    <div class="flex items-center justify-between my-4 sm:my-7">
      <h1 class="text-2xl sm:text-3xl">{{ route.meta.title }}</h1>
      <Button v-if="!isNew" size="sm" as-child
        ><RouterLink to="/tools/new"><Plus aria-hidden="true" />推荐工具</RouterLink></Button
      >
    </div>
    <template v-if="isNew">
      <section
        v-if="message"
        class="sheet p-6 grid justify-items-center text-center gap-4"
        role="status"
      >
        <CircleCheck class="size-10 text-success" aria-hidden="true" />
        <h2>{{ message }}</h2>
        <p class="text-muted">
          {{
            account.isSuper
              ? '可以在我的投稿查看收录详情。'
              : '你可以在我的投稿里查看审核进度和退回原因。'
          }}
        </p>
        <Button as-child><RouterLink to="/me/tool-submissions">查看我的投稿</RouterLink></Button>
      </section>
      <PublicationEditor
        v-else-if="account.isSuper"
        direct
        class="sheet p-4 sm:p-7"
        @done="message = $event"
      />
      <ProposalForm v-else class="sheet p-4 sm:p-7" @sent="message = '投稿成功，等待审核'" />
    </template>
    <template v-else>
      <FeedbackNote v-if="message" :message="message" class="mb-4" />
      <StatePanel
        v-if="problem"
        kind="error"
        title="记录加载失败"
        :description="problem"
        :retry="load"
      />
      <StatePanel v-else-if="loading" kind="loading" title="正在读取记录…" />
      <StatePanel
        v-else-if="!rows.length"
        kind="empty"
        :title="feedback ? '还没有失效反馈' : '还没有投稿'"
      >
        <Button as-child variant="outline"
          ><RouterLink to="/tools">浏览全部工具</RouterLink></Button
        >
      </StatePanel>
      <SwipeDeck v-else :label="feedback ? '失效反馈' : '工具投稿'" :key="page">
        <div class="records grid gap-4">
          <article
            v-for="row in rows"
            :key="row.id"
            class="sheet grid gap-3 p-5 wrap-anywhere"
            data-slide=""
          >
            <h2 class="text-xl">{{ row.name }}</h2>
            <template v-if="'state' in row">
              <p class="text-sm text-muted">
                {{ state[row.state] }} · {{ beijing(row.updated_at) }}
              </p>
              <p class="text-sm text-muted">{{ row.url }}</p>
              <p class="whitespace-pre-line">{{ row.experience }}</p>
              <p v-if="row.reason" class="text-action">退回原因 · {{ row.reason }}</p>
              <RouterLink
                v-if="row.tool_id"
                class="text-action inline-flex min-h-11 items-center"
                :to="'/tools/' + row.tool_id"
                >查看收录详情 →</RouterLink
              >
              <p v-else-if="row.state === 'approved' || row.state === 'exempt'" class="text-muted">
                该条目已下架。
              </p>
              <template
                v-if="account.isSuper && (row.state === 'pending' || row.state === 'returned')"
              >
                <Button variant="outline" @click="toggle(row.id)">{{
                  editing === row.id ? '取消发布' : '补齐信息并免审发布'
                }}</Button>
                <PublicationEditor v-if="editing === row.id" direct :item="row" @done="sent" />
              </template>
              <Button
                v-else-if="row.state === 'returned'"
                variant="outline"
                @click="toggle(row.id)"
                >{{ editing === row.id ? '取消修改' : '修改投稿' }}</Button
              >
              <ProposalForm
                v-if="!account.isSuper && row.state === 'returned' && editing === row.id"
                :item="row"
                @sent="sent"
              />
            </template>
            <template v-else>
              <p class="text-sm text-muted">
                {{ row.outcome ? '已处理' : '待处理' }} · {{ beijing(row.created_at) }}
              </p>
              <p v-if="row.outcome" class="whitespace-pre-line">处理结果 · {{ row.outcome }}</p>
            </template>
          </article>
        </div>
      </SwipeDeck>
      <Pager v-model="page" :more="more" class="mt-5" />
    </template>
  </div>
</template>
<style scoped>
.inbox {
  max-width: 715px;
}
@media (max-width: 639px) {
  .records {
    display: contents;
  }
}
</style>
