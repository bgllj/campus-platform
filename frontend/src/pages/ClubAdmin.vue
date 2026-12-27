<script setup lang="ts">
import { ref, onMounted, nextTick } from 'vue'
import { Download, Plus, PenLine, RefreshCw } from '@lucide/vue'
import { useAccount } from '@/lib/account'
import { readData, explain, ApiFailure } from '@/lib/api'
import { displayDate, useResource, type Managed, type Club, safeLink } from '@/lib/club'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import { Button } from '@/components/ui/button'
import ActivityEditor from '@/components/ActivityEditor.vue'
import ShareLink from '@/components/ShareLink.vue'
const account = useAccount()
const panel = ref<'events' | 'club' | 'editor'>('events')
const { data: club, error: clubError, load: reloadClub } = useResource<Club>('/api/v1/admin/club')
const current = ref<Managed>()
const page = ref(1)
const events = ref<Managed[]>()
const listError = ref('')
const pending = ref(false)
const message = ref('')
const problem = ref('')
const heading = ref<HTMLElement>()
function clear() {
  message.value = ''
  problem.value = ''
}
function select(next: typeof panel.value, item?: Managed) {
  clear()
  current.value = item
  panel.value = next
  void nextTick(() => {
    heading.value?.focus()
    heading.value?.scrollIntoView()
  })
}
async function load(p = page.value) {
  if (pending.value) return
  pending.value = true
  listError.value = ''
  events.value = undefined
  try {
    const result = await readData(`/api/v1/admin/activities?page=${p}`)
    if (!Array.isArray(result)) throw new ApiFailure(502)
    events.value = result
    page.value = p
  } catch (e) {
    listError.value = explain(e)
  } finally {
    pending.value = false
  }
}
onMounted(() => load())
function refresh(p = page.value) {
  clear()
  void load(p)
}
function resetClub() {
  clear()
  void reloadClub()
}
function cancel() {
  select('events')
  void load()
}

function saved(item: Managed) {
  select('events')
  message.value = item.activity.published ? '已发布，活动链接可分享。' : '已保存草稿。'
  void load(item.activity.version === 1 ? 1 : page.value)
}
async function saveClub() {
  if (!club.value || pending.value) return
  clear()
  if (club.value.channel_url && !safeLink(club.value.channel_url)) {
    problem.value = '请填写 HTTPS 官方通知地址，或留空。'
    return
  }
  pending.value = true
  try {
    club.value = (await readData('/api/v1/admin/club', {
      method: 'PUT',
      body: club.value,
      csrf: account.profile?.csrf_token,
    })) as Club
    message.value = '已更新首页资料。'
  } catch (e) {
    problem.value = explain(e)
  } finally {
    pending.value = false
  }
}
async function download(item: Managed) {
  if (pending.value) return
  clear()
  pending.value = true
  try {
    const data = await readData(`/api/v1/admin/activities/${item.id}/export`, {
      method: 'POST',
      body: {},
      csrf: account.profile?.csrf_token,
      csv: true,
    })
    if (!(data instanceof Blob)) throw new ApiFailure(502)
    const url = URL.createObjectURL(data)
    const a = document.createElement('a')
    a.href = url
    a.download = 'registrations-' + item.id + '.csv'
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 30000)
    message.value = '已生成「' + item.activity.title + '」的报名表。请妥善保管，使用后及时删除。'
  } catch (e) {
    problem.value = explain(e)
  } finally {
    pending.value = false
  }
}
</script>
<template>
  <div class="wrap max-w-4xl py-10">
    <h1 ref="heading" tabindex="-1" class="mb-6">协会管理</h1>
    <ActivityEditor v-if="panel === 'editor'" :item="current" @cancel="cancel" @saved="saved" />
    <template v-else>
      <div class="mb-5 flex gap-2 border-b border-line pb-4">
        <Button
          v-for="key in ['events', 'club'] as const"
          :key="key"
          :disabled="pending"
          :variant="panel === key ? 'secondary' : 'ghost'"
          :aria-pressed="panel === key"
          @click="select(key)"
          >{{ key === 'events' ? '活动管理' : '协会资料' }}</Button
        >
      </div>
      <template v-if="panel === 'club'">
        <StatePanel
          v-if="clubError"
          kind="error"
          title="资料加载失败"
          :description="clubError"
          :retry="reloadClub"
        />
        <StatePanel v-else-if="!club" kind="loading" title="正在加载…" />
        <form v-else class="sheet editor-box grid gap-5" @submit.prevent="saveClub">
          <h2>首页与招新</h2>
          <label class="editor-field"
            >协会简介<textarea
              v-model.trim="club.intro"
              class="editor-control"
              maxlength="120"
              required
            />
          </label>
          <label class="editor-field"
            >活动方向<input
              v-model.trim="club.directions"
              class="editor-control"
              maxlength="100"
              required
          /></label>
          <label class="editor-check"
            ><input v-model="club.recruiting" type="checkbox" />正在招新</label
          >
          <label class="editor-field"
            >入会步骤或下次招新说明<textarea
              v-model.trim="club.steps"
              class="editor-control"
              rows="4"
              maxlength="1000"
              required
            />
          </label>
          <label class="editor-field"
            >官方通知渠道<input
              v-model.trim="club.channel"
              class="editor-control"
              maxlength="100"
              required
          /></label>
          <label class="editor-field"
            >官方通知链接（选填）<input
              v-model.trim="club.channel_url"
              type="url"
              placeholder="https://"
              class="editor-control"
              maxlength="1200"
          /></label>
          <FeedbackNote :problem="problem" :message="message" />
          <div class="flex flex-wrap gap-3">
            <Button :disabled="pending" type="submit">保存资料</Button>
            <Button v-if="problem" type="button" variant="outline" @click="resetClub"
              >重新加载</Button
            >
          </div>
        </form>
      </template>
      <div v-else class="grid gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2>活动列表</h2>
          <div class="flex gap-2">
            <Button
              size="icon"
              variant="outline"
              aria-label="刷新活动"
              :disabled="pending"
              @click="refresh()"
              ><RefreshCw aria-hidden="true"
            /></Button>
            <Button :disabled="pending" @click="select('editor')"
              ><Plus aria-hidden="true" />新建活动</Button
            >
          </div>
        </div>
        <FeedbackNote :message="message" :problem="problem" />
        <StatePanel
          v-if="listError"
          class="sheet"
          kind="error"
          title="活动加载失败"
          :description="listError"
          :retry="() => load()"
        />
        <StatePanel v-else-if="!events" class="sheet" kind="loading" title="正在加载…" />
        <StatePanel
          v-else-if="!events.length"
          class="sheet"
          kind="empty"
          :title="page === 1 ? '尚未创建活动' : '没有更多活动'"
        />
        <article v-for="item in events" :key="item.id" class="sheet editor-box">
          <div class="flex flex-wrap items-center gap-3">
            <span class="badge" :data-open="item.activity.published">{{
              item.activity.published ? '已发布' : '草稿'
            }}</span>
            <h3 class="text-xl">
              <RouterLink
                v-if="item.activity.published"
                :to="'/activities/' + item.id"
                class="hover:underline"
                >{{ item.activity.title }}</RouterLink
              >
              <template v-else>{{ item.activity.title }}</template>
            </h3>
          </div>
          <p class="mt-3 text-sm text-muted">
            {{ displayDate(item.activity.starts_at, item.activity.ends_at) }}（北京时间）
          </p>
          <p class="mb-4 mt-1 font-semibold">
            {{
              item.activity.mode === 'form'
                ? '站内表单 · 已报名 ' + item.registrations + ' 人'
                : item.activity.mode === 'external'
                  ? '外部链接'
                  : '无需报名'
            }}
          </p>
          <div class="flex flex-wrap gap-2">
            <Button variant="secondary" :disabled="pending" @click="select('editor', item)"
              ><PenLine aria-hidden="true" />编辑</Button
            >
            <ShareLink
              v-if="item.activity.published"
              :id="item.id"
              :form="item.activity.mode === 'form'"
            />
            <Button
              v-if="item.activity.mode === 'form'"
              variant="outline"
              :disabled="pending || !item.registrations"
              @click="download(item)"
              ><Download aria-hidden="true" />导出 CSV</Button
            >
          </div>
        </article>
        <p class="text-sm text-muted">
          仅站内表单可导出。报名资料在活动结束 90 天后清理，导出操作会留存审计记录。
        </p>
        <div
          v-if="page > 1 || events?.length === 20"
          class="flex items-center justify-center gap-4"
        >
          <Button variant="outline" :disabled="pending || page === 1" @click="refresh(page - 1)"
            >上一页</Button
          >
          <span>第 {{ page }} 页</span>
          <Button
            variant="outline"
            :disabled="pending || events?.length !== 20"
            @click="refresh(page + 1)"
            >下一页</Button
          >
        </div>
      </div>
    </template>
  </div>
</template>
