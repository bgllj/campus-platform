<script setup lang="ts">
import { ref } from 'vue'
import { Plus, Trash2 } from '@lucide/vue'
import { useAccount } from '@/lib/account'
import { ApiFailure, explain, readData } from '@/lib/api'
import {
  safeLink,
  kinds,
  answerProblem,
  type Activity,
  type Managed,
  type Question,
} from '@/lib/club'
import FeedbackNote from './ui/FeedbackNote.vue'
import { Button } from './ui/button'
import TimeInput from './TimeInput.vue'
const props = defineProps<{ item?: Managed }>()
const emit = defineEmits<{ saved: [item: Managed]; cancel: [] }>()
const account = useAccount()
const fresh = (): Question => ({ label: '', kind: 'text', required: true, options: [] })
const locked = props.item?.locked ?? false
const a = ref<Activity>(
  props.item
    ? JSON.parse(JSON.stringify(props.item.activity))
    : {
        title: '',
        description: '',
        version: 0,
        place: '',
        eligibility: '',
        starts_at: '',
        ends_at: '',
        mode: 'form',
        signup_start: null,
        signup_end: null,
        signup_url: '',
        questions: [fresh()],
        team_keyword: '',
        recap: '',
        published: false,
      },
)
const problem = ref('')
const busy = ref(false)
function problemFor(v: Activity) {
  if (Date.parse(v.ends_at) <= Date.parse(v.starts_at)) return '活动结束时间须晚于开始时间。'
  if (
    v.mode !== 'none' &&
    (!v.signup_start ||
      !v.signup_end ||
      Date.parse(v.signup_start) >= Date.parse(v.signup_end) ||
      Date.parse(v.signup_end) > Date.parse(v.ends_at))
  )
    return '请按先后顺序填写报名时间，截止时间不能晚于活动结束。'
  if (v.mode === 'external' && !safeLink(v.signup_url)) return '请填写包含域名的 HTTPS 报名地址。'
  if (v.mode !== 'form') return ''
  if (!v.questions.length) return '请至少添加一道题。'
  if (new Set(v.questions.map((q) => q.label.trim())).size !== v.questions.length)
    return '题目不能重复。'
  for (const [i, q] of v.questions.entries()) {
    const prefix = '第 ' + (i + 1) + ' 题'
    if (!q.label.trim()) return prefix + '缺少标题。'
    if (
      q.kind !== 'text' &&
      (q.options.length < 2 ||
        q.options.length > 8 ||
        q.options.some((o) => o.length > 40) ||
        new Set(q.options).size !== q.options.length)
    )
      return prefix + '需要 2 至 8 个不同的选项，每项最多 40 个字符。'
    if ([q.label, ...q.options].some((o) => answerProblem(fresh(), [o])))
      return prefix + '请移除联系方式、证件、密码或长数字。'
  }
  return ''
}
async function save() {
  if (busy.value) return
  const v = { ...a.value }
  if (v.mode === 'none') {
    v.signup_start = null
    v.signup_end = null
  }
  if (v.mode !== 'external') v.signup_url = ''
  v.questions =
    v.mode !== 'form'
      ? []
      : locked
        ? v.questions
        : v.questions.map((q) => ({
            ...q,
            label: q.label.trim(),
            options: q.kind === 'text' ? [] : q.options.map((o) => o.trim()).filter(Boolean),
          }))
  problem.value = problemFor(v)
  if (problem.value) return
  busy.value = true
  try {
    const id = props.item?.id
    const item = (await readData(
      id ? `/api/v1/admin/activities/${id}` : '/api/v1/admin/activities',
      { method: id ? 'PUT' : 'POST', csrf: account.profile?.csrf_token, body: v },
    )) as Managed
    emit('saved', item)
  } catch (e) {
    problem.value =
      e instanceof ApiFailure && e.status === 409
        ? '活动已更新或已有报名。请返回列表刷新后再编辑。'
        : e instanceof ApiFailure && e.status === 422
          ? '请检查时间、必填项和题目。请勿使用敏感信息，外链须为 HTTPS 公网地址。'
          : explain(e)
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <form class="grid min-w-0 gap-5" @submit.prevent="save">
    <div class="sheet editor-box grid gap-5">
      <div>
        <h2>{{ item ? '编辑活动' : '新建活动' }}</h2>
        <p class="mt-2 text-sm text-muted">所有时间均为北京时间。标注选填的内容可以留空。</p>
      </div>
      <label class="editor-field"
        >活动名称<input v-model.trim="a.title" class="editor-control" maxlength="80" required
      /></label>
      <div class="grid gap-4 sm:grid-cols-2">
        <label class="editor-field">开始时间<TimeInput v-model="a.starts_at" /></label>
        <label class="editor-field"
          >结束时间<TimeInput v-model="a.ends_at" :disabled="locked"
        /></label>
        <label class="editor-field"
          >活动地点<input v-model.trim="a.place" class="editor-control" maxlength="120" required
        /></label>
        <label class="editor-field"
          >参加条件<input
            v-model.trim="a.eligibility"
            class="editor-control"
            maxlength="160"
            required
        /></label>
      </div>
      <label class="editor-field"
        >活动介绍<textarea
          v-model.trim="a.description"
          class="editor-control"
          maxlength="2000"
          rows="4"
          required
        />
      </label>
      <label class="editor-field"
        >组队关键词（选填）<input
          v-model.trim="a.team_keyword"
          class="editor-control"
          maxlength="40"
          placeholder="填写后显示「找备赛伙伴」入口"
      /></label>
      <label class="editor-field"
        >活动回顾（选填）<textarea
          v-model.trim="a.recap"
          class="editor-control"
          maxlength="1500"
          rows="2"
          placeholder="活动结束后公开"
        />
      </label>
    </div>
    <div class="sheet editor-box grid gap-5">
      <h2>报名设置</h2>
      <p class="rounded-lg bg-paper px-4 py-3 text-sm">
        {{
          locked
            ? '已收到报名，题目、报名方式与活动结束时间已锁定。'
            : '收到第一份报名后，将锁定题目、报名方式与活动结束时间。'
        }}
      </p>
      <label class="editor-field"
        >报名方式<select
          v-model="a.mode"
          class="editor-control"
          :disabled="locked"
          @change="a.mode === 'form' && !a.questions.length && a.questions.push(fresh())"
        >
          <option value="form">站内表单</option>
          <option value="external">外部链接</option>
          <option value="none">无需报名</option>
        </select></label
      >
      <div v-if="a.mode !== 'none'" class="grid gap-4 sm:grid-cols-2">
        <label class="editor-field">报名开始<TimeInput v-model="a.signup_start" /></label>
        <label class="editor-field">报名截止<TimeInput v-model="a.signup_end" /></label>
      </div>
      <label v-if="a.mode === 'external'" class="editor-field"
        >已核验的 HTTPS 报名链接<input
          v-model.trim="a.signup_url"
          type="url"
          required
          class="editor-control"
          maxlength="1200"
          placeholder="https://"
      /></label>
      <template v-if="a.mode === 'form'">
        <div>
          <h3 class="text-lg">表单题目 · {{ a.questions.length }} / 12</h3>
          <p class="mt-1 text-sm text-muted">
            登录后每人提交一次。禁止收集学号、证件、联系方式和密码。
          </p>
        </div>
        <fieldset
          v-for="(q, i) in a.questions"
          :key="i"
          class="grid min-w-0 gap-3 rounded-xl border border-line bg-background p-4"
          :disabled="locked"
        >
          <legend class="px-1 font-bold">第 {{ i + 1 }} 题</legend>
          <label class="editor-field"
            >题目<input v-model="q.label" required class="editor-control" maxlength="80"
          /></label>
          <div class="flex flex-wrap items-end justify-between gap-3">
            <label class="editor-field min-w-32"
              >题型<select v-model="q.kind" class="editor-control">
                <option v-for="(name, k) in kinds" :key="k" :value="k">{{ name }}</option>
              </select></label
            >
            <label class="editor-check"><input v-model="q.required" type="checkbox" />必填</label>
            <Button
              v-if="!locked"
              variant="ghost"
              class="text-destructive"
              type="button"
              :disabled="a.questions.length === 1"
              :aria-label="'删除第 ' + (i + 1) + ' 题'"
              @click="a.questions.splice(i, 1)"
              ><Trash2 aria-hidden="true" />删除</Button
            >
          </div>
          <label v-if="q.kind !== 'text'" class="editor-field"
            >选项（每行一个，共 2 至 8 个）<textarea
              required
              rows="3"
              class="editor-control"
              :value="q.options.join('\n')"
              @input="q.options = ($event.target as HTMLTextAreaElement).value.split(/\r?\n/)"
            />
          </label>
        </fieldset>
        <Button
          v-if="!locked"
          type="button"
          variant="outline"
          :disabled="a.questions.length >= 12"
          @click="a.questions.push(fresh())"
          ><Plus aria-hidden="true" />添加题目</Button
        >
      </template>
    </div>
    <div class="sheet editor-box grid gap-4">
      <label class="editor-check font-bold"
        ><input v-model="a.published" type="checkbox" />公开发布</label
      >
      <p class="text-sm text-muted">
        {{ a.published ? '保存后，访客可打开活动链接。' : '保存为草稿，已分享的链接将暂停访问。' }}
      </p>
      <FeedbackNote :problem="problem" />
      <div class="flex flex-wrap gap-3">
        <Button type="submit" :disabled="busy">{{
          busy ? '正在保存…' : a.published ? '保存并发布' : '保存草稿'
        }}</Button>
        <Button type="button" variant="outline" :disabled="busy" @click="emit('cancel')"
          >返回列表</Button
        >
      </div>
    </div>
  </form>
</template>
