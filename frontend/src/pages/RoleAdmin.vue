<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronLeft, History, Search, ShieldCheck, UsersRound } from '@lucide/vue'
import { useAccount, type Account } from '@/lib/account'
import { useList, useWrite } from '@/lib/collection'
import { beijing } from '@/lib/club'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import Pager from '@/components/teams/TeamPager.vue'

type Role = Account['role']
type Person = Pick<Account, 'id' | 'role' | 'nickname'> & { status: string; version: number }
type Log = {
  id: number
  actor: string
  actor_id: string
  version: number | null
  subject: string
  subject_id: string
  action: string
  created_at: string
}
const names = { member: '普通会员', admin: '管理员', super_admin: '超级管理员' }
const actions: Record<string, string> = {
  'role.member.admin': '普通会员 → 管理员',
  'role.admin.member': '管理员 → 普通会员',
  'role.member.super': '普通会员 → 超级管理员',
  'role.admin.super': '管理员 → 超级管理员',
  'role.super.member': '超级管理员 → 普通会员',
  'role.super.admin': '超级管理员 → 管理员',
  'role.bootstrap': '首次指定超级管理员',
  'admin.bootstrap': '首次指定管理员',
}
const account = useAccount()
const logs = ref(false),
  page = ref(1),
  term = ref(''),
  query = ref('')
const {
  rows,
  more,
  problem: error,
  loading,
  load,
} = useList<Person | Log>(() =>
  logs.value
    ? `/api/v1/admin/role-events?page=${page.value}`
    : `/api/v1/admin/users?page=${page.value}&q=${encodeURIComponent(query.value)}`,
)
const { save, busy, problem, message } = useWrite()
const editing = ref<Person>(),
  nextRole = ref<Role>('member'),
  confirmId = ref('')
const sensitive = computed(
  () => editing.value?.role === 'super_admin' || nextRole.value === 'super_admin',
)
function resetConfirmation() {
  confirmId.value = ''
  problem.value = ''
}
function cancel() {
  editing.value = undefined
  resetConfirmation()
}
function reload() {
  cancel()
  void load()
}
function turnPage(value: number) {
  cancel()
  page.value = value
}
function select(history: boolean) {
  cancel()
  logs.value = history
  page.value = 1
  message.value = ''
}
function search() {
  cancel()
  message.value = ''
  const next = term.value.trim()
  if (query.value === next && page.value === 1) void load()
  query.value = next
  page.value = 1
}
function edit(row: Person) {
  cancel()
  message.value = ''
  editing.value = row
  nextRole.value = row.role
}
async function submit() {
  const row = editing.value
  if (!row || nextRole.value === row.role || busy.value) return
  if (sensitive.value && confirmId.value.trim() !== row.id) {
    problem.value = '请核对目标账号的完整编号。'
    return
  }
  if (
    !window.confirm(
      `确认将「${row.nickname}」从${names[row.role]}改为${names[nextRole.value]}？该账号所有设备都须重新登录。`,
    )
  )
    return
  const ok = await save(
    `/api/v1/admin/users/${row.id}/role`,
    {
      version: row.version,
      role: nextRole.value,
      confirm_id: sensitive.value ? row.id : undefined,
    },
    'PUT',
  )
  if (!ok) return
  message.value = `已将「${row.nickname}」设为${names[nextRole.value]}，原登录会话已撤销。`
  cancel()
  await load()
}
</script>
<template>
  <div class="wrap page-section max-w-4xl">
    <RouterLink to="/me" class="inline-flex min-h-11 items-center text-sm text-action"
      ><ChevronLeft class="size-4" aria-hidden="true" />个人资料</RouterLink
    >
    <header class="mb-6 mt-2 flex flex-wrap items-center justify-between gap-4">
      <div>
        <h1 class="max-sm:text-3xl">用户与权限</h1>
        <p class="mt-2 text-sm text-muted">
          任免前请核对账号编号。角色变更会撤销该账号的全部会话。
        </p>
      </div>
      <Button variant="outline" :disabled="busy" @click="select(!logs)"
        ><component :is="logs ? UsersRound : History" aria-hidden="true" />{{
          logs ? '返回用户列表' : '任免记录'
        }}</Button
      >
    </header>
    <form v-if="!logs" role="search" class="mb-5 flex gap-2" @submit.prevent="search">
      <input
        class="editor-control min-w-0 flex-1"
        maxlength="64"
        type="search"
        v-model="term"
        placeholder="搜索昵称或完整账号编号"
        aria-label="搜索昵称或完整账号编号"
      />
      <Button :disabled="busy" type="submit"><Search aria-hidden="true" />搜索</Button>
    </form>
    <FeedbackNote :message="message" />
    <StatePanel v-if="error" kind="error" :title="error" :retry="load" />
    <StatePanel v-else-if="loading" kind="loading" title="正在读取记录…" />
    <StatePanel
      v-else-if="!rows.length"
      kind="empty"
      :title="logs ? '还没有任免记录' : '没有匹配的用户'"
    />
    <section
      v-else
      :aria-label="logs ? '任免记录' : '用户列表'"
      class="sheet divide-y divide-line px-4 sm:px-7"
    >
      <article v-for="row in rows" :key="row.id" class="py-5 wrap-anywhere">
        <template v-if="'role' in row">
          <div class="flex items-center gap-3">
            <span
              class="hidden size-11 shrink-0 items-center justify-center rounded-2xl bg-paper text-action sm:flex"
              ><component
                :is="row.role === 'member' ? UsersRound : ShieldCheck"
                aria-hidden="true"
                class="size-5"
            /></span>
            <div class="min-w-0 grow">
              <div class="flex flex-wrap gap-2 items-center">
                <h2 class="text-lg">{{ row.nickname }}</h2>
                <span class="badge" :data-open="row.role !== 'member'">{{ names[row.role] }}</span>
                <span v-if="row.status !== 'active'" class="text-sm text-destructive">已封禁</span>
              </div>
              <code class="mt-1 block text-xs text-muted select-all">{{ row.id }}</code>
            </div>
            <span v-if="account.profile?.id === row.id" class="shrink-0 text-sm text-muted"
              >当前账号</span
            >
            <Button
              v-else
              variant="outline"
              class="shrink-0"
              :aria-label="'设置角色 ' + row.nickname"
              :disabled="busy || row.status !== 'active'"
              @click="edit(row)"
              >设置角色</Button
            >
          </div>
          <form
            v-if="editing?.id === row.id"
            class="mt-4 grid gap-4 rounded-2xl bg-paper p-4"
            @submit.prevent="submit"
            @keydown.esc="!busy && cancel()"
          >
            <label class="editor-field"
              >新角色<select
                v-model="nextRole"
                class="editor-control"
                :disabled="busy"
                @change="resetConfirmation"
              >
                <option v-for="(name, k) in names" :key="k" :value="k">{{ name }}</option>
              </select></label
            >
            <p class="text-sm text-muted">
              {{
                nextRole === 'super_admin'
                  ? '可任免管理员、管理全站并免审发布本人内容。仍须回避本人案件。'
                  : nextRole === 'admin'
                    ? '可管理协会、活动、组队、工具与反馈。不能审核自己的内容。'
                    : '可使用普通会员功能，不再拥有站点管理权限。'
              }}
            </p>
            <label v-if="sensitive" class="editor-field"
              >再次输入目标账号编号<input
                v-model="confirmId"
                class="editor-control"
                maxlength="36"
                required
                autocomplete="off"
                :disabled="busy"
            /></label>
            <FeedbackNote :problem="problem" />
            <div class="flex flex-wrap gap-2">
              <Button type="submit" :disabled="busy || nextRole === row.role">确认变更</Button>
              <Button type="button" variant="outline" :disabled="busy" @click="cancel">取消</Button>
              <Button v-if="problem" type="button" variant="ghost" @click="reload">重新加载</Button>
            </div>
          </form>
        </template>
        <template v-else>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <strong>{{ actions[row.action] ?? row.action }}</strong><span
              class="text-sm text-muted"
              >{{ beijing(row.created_at) }}</span
            >
          </div>
          <div class="mt-2 grid gap-2 text-sm sm:grid-cols-2">
            <div>
              操作人 {{ row.actor }}
              <code class="block text-xs text-muted">{{ row.actor_id }}</code>
            </div>
            <div>
              目标账号 {{ row.subject }}<span v-if="row.version"> · 版本 {{ row.version }}</span>
              <code class="block text-xs text-muted">{{ row.subject_id }}</code>
            </div>
          </div>
        </template>
      </article>
    </section>
    <Pager v-if="!busy" :model-value="page" :more="more" @update:model-value="turnPage" />
  </div>
</template>
