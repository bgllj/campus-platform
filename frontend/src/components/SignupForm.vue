<script setup lang="ts">
import { ref, computed, nextTick } from 'vue'
import { useAccount } from '@/lib/account'
import { ApiFailure, readData, explain } from '@/lib/api'
import { useResource, beijing, answerProblem, kinds, type Published } from '@/lib/club'
import SwipeDeck from './SwipeDeck.vue'
import StatePanel from './ui/StatePanel.vue'
import FeedbackNote from './ui/FeedbackNote.vue'
import { Button } from './ui/button'
const props = defineProps<{ event: Published }>()
const emit = defineEmits<{ refresh: [] }>()
const account = useAccount()
const path = `/api/v1/activities/${props.event.id}/registration` as const
type Receipt = { submitted_at: string | null }
const { data, error, load } = useResource<Receipt>(path)
const { questions, version } = props.event.activity
const steps = ref<InstanceType<typeof SwipeDeck>>()
const answers = ref(questions.map(() => [] as string[]))
const consent = ref(false)
const saving = ref(false)
const tried = ref(false)
const problem = ref('')
const stale = ref(false)
const problems = computed(() => questions.map((q, i) => answerProblem(q, answers.value[i] ?? [])))
async function submit() {
  if (saving.value || !account.profile || stale.value) return
  problem.value = ''
  tried.value = true
  const index = problems.value.findIndex(Boolean)
  if (index >= 0 || !consent.value) {
    await nextTick()
    steps.value?.show(index >= 0 ? index : questions.length, true)
    document
      .querySelector<HTMLElement>(
        index >= 0 ? '#question-' + index + ' :is(input,textarea)' : '#consent',
      )
      ?.focus()
    return
  }
  saving.value = true
  try {
    const body = {
      answers: answers.value.map((row) => row.filter((v) => v.trim())),
      consent: true,
      version,
    }
    data.value = (await readData(path, {
      method: 'POST',
      csrf: account.profile.csrf_token,
      body,
    })) as Receipt
  } catch (e) {
    const status = e instanceof ApiFailure ? e.status : 0
    stale.value = status === 409
    problem.value = stale.value ? '活动有变动、报名已结束或已提交，请刷新确认。' : explain(e)
    if (status === 401) await account.restore()
  } finally {
    saving.value = false
  }
}
function refresh() {
  emit('refresh')
  void load()
  stale.value = false
  problem.value = ''
}
</script>
<template>
  <StatePanel
    v-if="error"
    kind="error"
    title="无法确认报名状态"
    :description="error"
    :retry="load"
  />
  <p v-else-if="!data" role="status">正在确认报名状态…</p>
  <FeedbackNote
    v-else-if="data.submitted_at"
    :message="'已成功报名 · ' + beijing(data.submitted_at) + '（北京时间）。无需重复提交。'"
    class="mt-3"
  />
  <form v-else-if="event.state === 'open'" class="grid gap-5" novalidate @submit.prevent="submit">
    <p class="rounded-lg bg-paper px-4 py-3 text-sm">
      每个账号只能提交一次。请勿填写证件、学号、联系方式或密码。
    </p>
    <SwipeDeck ref="steps" label="报名步骤">
      <fieldset
        data-slide=""
        v-for="(q, i) in questions"
        :id="'question-' + i"
        :key="i"
        :disabled="saving"
        class="min-w-0 border-b border-line p-1 pb-3 sm:p-0 sm:pb-4"
        :aria-describedby="tried && problems[i] ? 'problem-' + i : undefined"
      >
        <legend class="mb-2 font-bold">
          {{ i + 1 }}. {{ q.label }}
          <span class="text-sm font-normal text-muted"
            >{{ kinds[q.kind] }} · {{ q.required ? '必填' : '选填' }}</span
          >
        </legend>
        <textarea
          v-if="q.kind === 'text'"
          class="editor-control"
          :aria-label="q.label"
          :required="q.required"
          rows="3"
          maxlength="300"
          placeholder="最多 300 个字符"
          :value="answers[i]?.[0]"
          @input="answers[i] = [($event.target as HTMLTextAreaElement).value]"
        />
        <template v-else>
          <label v-for="option in q.options" :key="option" class="editor-check">
            <input
              v-if="q.kind === 'single'"
              type="radio"
              :name="'answer-' + i"
              :checked="answers[i]?.[0] === option"
              :value="option"
              @change="answers[i] = [option]"
            />
            <input v-else v-model="answers[i]" type="checkbox" :value="option" />
            {{ option }}
          </label>
          <button
            v-if="!q.required && q.kind === 'single' && answers[i]?.length"
            type="button"
            class="min-h-11 text-sm text-action"
            @click="answers[i] = []"
          >
            清空选择
          </button>
        </template>
        <p
          v-if="tried && problems[i]"
          :id="'problem-' + i"
          class="mt-2 text-sm text-destructive"
          role="alert"
        >
          {{ problems[i] }}
        </p>
      </fieldset>
      <div data-slide="" class="p-1 sm:p-0">
        <p class="mb-3 font-semibold sm:hidden">
          提交前确认 · 已填写
          {{ answers.filter((row) => row.some((answer) => answer.trim())).length }} /
          {{ questions.length }} 题
        </p>
        <label class="editor-check text-sm"
          ><input
            id="consent"
            v-model="consent"
            type="checkbox"
            required
            :disabled="saving"
          />我同意协会管理员为组织本活动查看和导出我的昵称、提交时间与答案。本站在活动结束 90
          天后清理报名记录。</label
        >
        <p v-if="tried && !consent" class="mt-2 text-sm text-destructive" role="alert">
          提交前请确认报名信息的用途。
        </p>
      </div>
      <template #pagination="{ current, show }">
        <div class="mt-3 flex items-center justify-between gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            :disabled="!current || saving"
            @click="show(current - 1)"
            >上一步</Button
          >
          <span role="status" class="text-sm text-muted"
            >{{ current + 1 }} / {{ questions.length + 1 }} 步</span
          >
          <Button
            type="button"
            size="sm"
            v-if="current < questions.length"
            :disabled="saving"
            @click="show(current + 1)"
            >{{ current + 1 === questions.length ? '确认信息' : '下一题' }}</Button
          >
          <Button v-else-if="!stale" type="submit" size="sm" :disabled="saving">{{
            saving ? '正在提交…' : '提交报名'
          }}</Button>
        </div>
      </template>
    </SwipeDeck>
    <FeedbackNote :problem="problem" />
    <Button v-if="stale" type="button" variant="outline" @click="refresh">刷新报名状态</Button>
    <Button v-else class="hidden sm:inline-flex" type="submit" size="lg" :disabled="saving">{{
      saving ? '正在提交…' : '提交报名'
    }}</Button>
  </form>
</template>
