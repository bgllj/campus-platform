<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { ExternalLink } from '@lucide/vue'
import { useWrite } from '@/lib/collection'
import { toolCategories, publicUrl, domain, splitTags, type Proposal, type Tool } from '@/lib/tools'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
const props = defineProps<{ item: Proposal | Tool }>()
const emit = defineEmits<{ done: [message: string] }>()
const item = props.item
const current = 'listed' in item ? item : null
const reason = ref(''),
  tags = ref(current?.tags.join('，') ?? ''),
  positive = ref(true)
const { save, problem, busy } = useWrite()
const publication = reactive({
  name: item.name,
  url: item.url,
  category: current?.category ?? 'development',
  summary: current?.summary ?? '',
  scenario: current?.scenario ?? '',
  steps: current?.steps ?? '',
  fee: current?.fee ?? '',
  requires_login: current?.requires_login ?? false,
  featured_rank: current?.featured_rank ?? null,
  verified: false,
})
const validUrl = computed(() => publicUrl(publication.url))
watch(
  () => [publication.url, publication.requires_login, publication.fee],
  () => (publication.verified = false),
)
const label = computed(() =>
  current ? (current.listed ? '核验并保存' : '核验并重新上架') : '审核通过并收录',
)
const negative = current ? '确认下架' : '退回投稿'
async function submit() {
  if (!reason.value.trim()) {
    problem.value = '请填写处理理由。'
    return
  }
  const values = splitTags(tags.value)
  if (positive.value) {
    if (!validUrl.value) {
      problem.value = '请使用公开的 HTTPS 原址。'
      return
    }
    if (
      !values.length ||
      values.length > 6 ||
      values.some((v) => Array.from(v).length > 20) ||
      new Set(values.map((v) => v.toLowerCase())).size !== values.length
    ) {
      problem.value = '请填写 1 至 6 个不同的标签，每个最多 20 字。'
      return
    }
    if (!publication.verified) {
      problem.value = '请先核对链接和使用条件。'
      return
    }
  } else if (current && !window.confirm('确认下架“' + item.name + '”并清空推荐位？')) return
  const body = {
    version: item.version,
    action: positive.value ? (current ? 'save' : 'approve') : current ? 'unlist' : 'return',
    reason: reason.value.trim(),
    publication: positive.value ? { ...publication, tags: values } : undefined,
  }
  const result = current
    ? await save(`/api/v1/admin/tools/${item.id}`, body, 'PUT')
    : await save(`/api/v1/admin/tool-submissions/${item.id}/reviews`, body)
  if (result)
    emit(
      'done',
      positive.value
        ? current
          ? '已更新工具，核验记录已保存。'
          : '工具已收录。'
        : current
          ? '已下架并清除推荐位。'
          : '投稿已退回，投稿人可修改后重提。',
    )
}
function choose(action: boolean) {
  positive.value = action
  problem.value = ''
}
</script>
<template>
  <form
    class="mt-4 grid gap-4 border-t border-line pt-4"
    @submit.prevent="submit"
    @input="problem = ''"
  >
    <div v-if="!current || current.listed" class="flex gap-2">
      <Button
        type="button"
        size="sm"
        :aria-pressed="positive"
        :variant="positive ? 'secondary' : 'outline'"
        @click="choose(true)"
        >{{ current ? '复核信息' : '填写收录信息' }}</Button
      >
      <Button
        type="button"
        size="sm"
        :aria-pressed="!positive"
        :variant="positive ? 'outline' : 'secondary'"
        @click="choose(false)"
        >{{ current ? '下架工具' : '退回修改' }}</Button
      >
    </div>
    <template v-if="positive">
      <label v-if="current" class="editor-field"
        >工具原址<input
          required
          type="url"
          maxlength="1200"
          class="editor-control"
          v-model="publication.url"
          spellcheck="false"
      /></label>
      <div class="rounded-xl bg-paper p-4 text-sm">
        <p class="text-muted">请在隔离浏览环境核对原站和最终落地页。切勿输入账号或下载未知文件。</p>
        <a
          v-if="validUrl"
          :href="validUrl"
          target="_blank"
          rel="noopener noreferrer nofollow ugc"
          class="min-h-11 inline-flex items-center gap-2 text-action font-semibold"
          >打开核验 · {{ domain(validUrl)
          }}<ExternalLink class="size-4 shrink-0" aria-hidden="true"
        /></a>
        <p v-else class="text-destructive">链接格式无效，无法收录。</p>
      </div>
      <div class="grid gap-4 sm:grid-cols-2">
        <label class="editor-field"
          >工具名称<input required maxlength="60" v-model="publication.name" class="editor-control"
        /></label>
        <label class="editor-field"
          >分类<select v-model="publication.category" class="editor-control">
            <option v-for="(label, key) in toolCategories" :key="key" :value="key">
              {{ label }}
            </option>
          </select></label
        >
      </div>
      <label class="editor-field"
        >一句话用途<input
          required
          maxlength="100"
          v-model="publication.summary"
          class="editor-control"
      /></label>
      <label class="editor-field"
        >标签<input
          required
          v-model="tags"
          maxlength="150"
          placeholder="用逗号分隔，最多 6 个标签"
          class="editor-control"
      /></label>
      <label class="editor-field"
        >适用场景<textarea
          required
          maxlength="300"
          v-model="publication.scenario"
          rows="2"
          class="editor-control"
        ></textarea>
      </label>
      <label class="editor-field"
        >首次操作<textarea
          required
          maxlength="600"
          v-model="publication.steps"
          rows="3"
          class="editor-control"
        ></textarea>
      </label>
      <div class="grid gap-3 sm:grid-cols-3">
        <label class="editor-field"
          >费用说明<input
            required
            maxlength="40"
            v-model="publication.fee"
            class="editor-control"
            placeholder="免费或收费规则"
        /></label>
        <label class="editor-field"
          >原站账号<select v-model="publication.requires_login" class="editor-control">
            <option :value="false">无需登录</option>
            <option :value="true">需要登录</option>
          </select></label
        >
        <label class="editor-field"
          >首页推荐位<select v-model="publication.featured_rank" class="editor-control">
            <option :value="null">不推荐</option>
            <option v-for="n in 3" :key="n" :value="n">第 {{ n }} 位</option>
          </select></label
        >
      </div>
      <label class="editor-check"
        ><input
          required
          type="checkbox"
          v-model="publication.verified"
        />已实际打开原站，核对地址、用途、费用和登录要求</label
      >
    </template>
    <label class="editor-field"
      >处理理由<input
        required
        v-model="reason"
        maxlength="300"
        :placeholder="!positive && !current ? '退回理由将告知投稿人' : '简述本次核查和处理依据'"
        class="editor-control"
    /></label>
    <FeedbackNote :problem="problem" />
    <Button
      type="submit"
      :variant="positive ? 'default' : 'destructive'"
      :disabled="busy || (positive && !publication.verified)"
      >{{ positive ? label : negative }}</Button
    >
  </form>
</template>
