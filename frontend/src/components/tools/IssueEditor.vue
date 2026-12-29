<script setup lang="ts">
import { ref } from 'vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { publicUrl, domain, type Issue } from '@/lib/tools'
import { useWrite } from '@/lib/collection'
const props = defineProps<{ item: Issue }>()
const emit = defineEmits<{ done: [message: string] }>()
const outcome = ref(''),
  unlist = ref(false)
const { busy, problem, save } = useWrite()
async function resolve() {
  if (unlist.value && !window.confirm('确认下架工具并结案？')) return
  if (
    await save(`/api/v1/admin/tool-feedback/${props.item.id}/resolution`, {
      action: unlist.value ? 'unlist' : 'resolve',
      version: props.item.current_version,
      outcome: outcome.value.trim(),
    })
  )
    emit('done', unlist.value ? '工具已下架，反馈已处理。' : '反馈已处理。')
}
</script>
<template>
  <form @submit.prevent="resolve" class="grid gap-3 mt-3">
    <p class="whitespace-pre-line">{{ item.problem }}</p>
    <p class="text-muted text-sm">反馈时的地址 · {{ item.url }}</p>
    <p v-if="item.version !== item.current_version" class="text-action">
      工具已更新至第 {{ item.current_version }} 版。请核对新地址后结案，此反馈不能下架新版。
    </p>
    <p v-if="!item.listed" class="text-muted">工具现已下架。</p>
    <a
      v-else-if="publicUrl(item.current_url)"
      class="text-action inline-flex items-center min-h-11"
      target="_blank"
      rel="noopener noreferrer"
      :href="publicUrl(item.current_url)"
      >核对现址 · {{ domain(item.current_url) }} ↗</a
    >
    <label class="editor-field"
      >处理结果<textarea
        required
        maxlength="300"
        rows="2"
        class="editor-control"
        placeholder="处理结果会告知反馈人"
        v-model="outcome"
      ></textarea>
    </label>
    <label v-if="item.listed && item.version === item.current_version" class="editor-check"
      ><input type="checkbox" v-model="unlist" />确认失效，同时下架工具并清空推荐位</label
    >
    <FeedbackNote :problem="problem" />
    <Button type="submit" :disabled="busy || !outcome.trim()">{{
      unlist ? '下架并结案' : '记录结果并结案'
    }}</Button>
  </form>
</template>
