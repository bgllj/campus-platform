<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { CarFront, Layers, Pencil, Plus, Trophy, CodeXml, BookOpen } from '@lucide/vue'
import TeamLinks from '@/components/teams/TeamLinks.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import { Button } from '@/components/ui/button'
import { useResource } from '@/lib/club'
import { type TeamModule, useTeamWrite } from '@/lib/teams'

const icons: Record<string, typeof Layers> = {
  carpool: CarFront,
  competition: Trophy,
  project: CodeXml,
  study: BookOpen,
}
const path = '/api/v1/admin/team-modules'
const { data: modules, error, load } = useResource<TeamModule[]>(path)
const { save, problem, busy, message } = useTeamWrite()
const form = ref<TeamModule>()
const nameInput = ref<HTMLInputElement>()
const trigger = ref<HTMLElement>()
async function open(e: MouseEvent, item?: TeamModule) {
  if (busy.value) return
  trigger.value = e.currentTarget as HTMLElement
  form.value = item
    ? { ...item }
    : {
        code: '',
        name: '',
        description: '',
        position: Math.min(9999, (modules.value?.at(-1)?.position ?? 0) + 10),
        enabled: true,
        version: 0,
      }
  problem.value = message.value = ''
  await nextTick()
  nameInput.value?.focus()
}
function close() {
  form.value = undefined
  problem.value = ''
  void nextTick(() => trigger.value?.focus())
}
async function submit() {
  if (!form.value || busy.value) return
  const { code, name, description, position, enabled, version } = form.value
  if (!name.trim() || name.trim() === '全部') {
    problem.value = '请填写模块名称，“全部”用于汇总所有分类。'
    return
  }
  const old = modules.value?.find((m) => m.code === code)
  if (
    old?.enabled &&
    !enabled &&
    !confirm('停用后将隐藏该分类和相关招募，暂停新申请与通过审批。已有成员仍可使用群聊。确认停用？')
  )
    return
  const id = await save(
    code ? `${path}/${code}` : path,
    {
      name: name.trim(),
      description: description.trim(),
      position,
      enabled,
      version: version || undefined,
    },
    code ? 'PUT' : 'POST',
    !code,
  )
  if (!id) return
  close()
  await load()
  message.value = `已${code ? '保存' : '添加'}「${name.trim()}」 · ${enabled ? '已启用' : '已停用'}`
}
function retry() {
  close()
  load()
}
</script>
<template>
  <div class="wrap page-section max-w-5xl compact-group">
    <TeamLinks />
    <div class="my-5 flex flex-wrap items-center justify-between gap-3">
      <h1 class="max-sm:text-2xl">组队模块管理</h1>
      <Button class="rounded-full" :disabled="!!form || !modules" @click="open($event)"
        ><Plus aria-hidden="true" />添加模块</Button
      >
    </div>
    <p class="mb-5 text-sm text-muted">
      启用的模块会显示在「找队友」。排序值越小越靠前，同值按创建顺序排列。
    </p>
    <FeedbackNote :message="message" />
    <StatePanel v-if="error" kind="error" :title="error" :retry="load" />
    <StatePanel v-else-if="!modules" kind="loading" title="正在加载模块…" />
    <div v-else class="grid items-start gap-5" :class="{ 'lg:grid-cols-[1fr_22rem]': form }">
      <form
        v-if="form"
        class="sheet editor-box grid gap-4 lg:sticky lg:top-24 lg:col-start-2 lg:row-start-1"
        @submit.prevent="submit"
        @keydown.esc="!busy && close()"
      >
        <div>
          <h2>{{ form.code ? '编辑模块' : '添加模块' }}</h2>
          <p class="mt-1 text-sm text-muted">
            {{
              form.code === 'carpool'
                ? '使用拼车专属表单，改名后仍保留路线、出发时间和座位。'
                : '使用通用招募表单，包含技能、任务、时间和人数。'
            }}
          </p>
        </div>
        <label class="editor-field"
          >模块名称<input
            ref="nameInput"
            class="editor-control"
            v-model="form.name"
            maxlength="12"
            placeholder="例如 运动搭子"
            required
        /></label>
        <label class="editor-field"
          >模块说明<textarea
            class="editor-control"
            rows="2"
            v-model="form.description"
            maxlength="100"
            placeholder="选择分类时展示，可选"
          />
        </label>
        <div class="flex items-end gap-5">
          <label class="editor-field flex-1"
            >排序值<input
              type="number"
              class="editor-control"
              v-model.number="form.position"
              min="0"
              max="9999"
              required
          /></label>
          <label class="flex min-h-11 items-center gap-2 text-sm font-medium"
            ><input
              type="checkbox"
              class="size-5 accent-primary"
              v-model="form.enabled"
            />启用模块</label
          >
        </div>
        <FeedbackNote :problem="problem" />
        <div class="flex gap-2">
          <Button type="submit" :disabled="busy">{{ form.code ? '保存修改' : '确认添加' }}</Button>
          <Button type="button" :disabled="busy" variant="ghost" @click="close">取消</Button>
          <Button v-if="problem" type="button" variant="outline" @click="retry">重新加载</Button>
        </div>
      </form>
      <section aria-label="组队模块列表" class="sheet min-w-0 divide-y divide-line px-4 sm:px-6">
        <article
          v-for="item in modules"
          :key="item.code"
          class="flex items-center gap-3 py-5 sm:gap-5"
        >
          <div
            class="hidden size-11 shrink-0 place-items-center rounded-2xl bg-paper text-action sm:grid"
          >
            <component :is="icons[item.code] ?? Layers" aria-hidden="true" class="size-5" />
          </div>
          <div class="min-w-0 flex-1 wrap-anywhere">
            <div class="flex flex-wrap items-center gap-2">
              <h2 class="text-lg">{{ item.name }}</h2>
              <span class="badge" :data-open="item.enabled">{{
                item.enabled ? '已启用' : '已停用'
              }}</span>
            </div>
            <p class="mt-1 text-sm text-muted">{{ item.description || '暂无说明' }}</p>
            <p class="mt-1 text-xs text-muted">
              排序 {{ item.position }} ·
              {{ item.code === 'carpool' ? '拼车专属表单' : '通用招募表单' }}
            </p>
          </div>
          <Button
            variant="ghost"
            class="shrink-0 px-2"
            :aria-label="'编辑' + item.name"
            :disabled="!!form"
            @click="open($event, item)"
            ><Pencil aria-hidden="true" />编辑</Button
          >
        </article>
      </section>
    </div>
  </div>
</template>
