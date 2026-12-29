<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { ShieldCheck } from '@lucide/vue'
import { readData } from '@/lib/api'
import { operationError } from '@/lib/collection'
import { beijing } from '@/lib/club'
import { useAccount } from '@/lib/account'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import type { Ticket } from '@/lib/governance'
const props = defineProps<{ item: Ticket }>()
const emit = defineEmits<{ reviewed: [] }>()
const purpose = ref(''),
  problem = ref(''),
  pending = ref(false)
const snapshot = ref<{ body: string; sent_at: string }>()
const account = useAccount()
let timer: ReturnType<typeof setTimeout> | undefined
let request: AbortController | undefined
function clear() {
  request?.abort()
  clearTimeout(timer)
  snapshot.value = undefined
  pending.value = false
}
async function access() {
  clear()
  problem.value = ''
  request = new AbortController()
  const { signal } = request
  pending.value = true
  try {
    const data = (await readData(`/api/v1/admin/reports/${props.item.id}/evidence-access`, {
      method: 'POST',
      csrf: account.profile?.csrf_token,
      signal,
      body: { version: props.item.version, purpose: purpose.value },
    })) as { body: string; sent_at: string }
    if (signal.aborted || document.hidden) return
    snapshot.value = data
    emit('reviewed')
    timer = setTimeout(clear, 60000)
  } catch (e) {
    if (!signal.aborted) problem.value = operationError(e)
  } finally {
    if (!signal.aborted) pending.value = false
  }
}
onMounted(() => document.addEventListener('visibilitychange', clear))
onUnmounted(() => {
  clear()
  document.removeEventListener('visibilitychange', clear)
})
</script>
<template>
  <section class="rounded-xl bg-paper p-4 grid gap-3">
    <h3 class="flex gap-2 items-center font-semibold">
      <ShieldCheck class="size-5 text-action" aria-hidden="true" />单条消息核验
    </h3>
    <template v-if="snapshot">
      <blockquote class="whitespace-pre-wrap select-none">{{ snapshot.body }}</blockquote>
      <p class="text-muted text-sm">{{ beijing(snapshot.sent_at) }} · 60 秒后收起</p>
      <Button type="button" variant="outline" @click="clear">收起证据</Button>
    </template>
    <template v-else>
      <p class="text-sm text-muted">每次查看都会记录用途。仅限核查本案，请勿复制或转发。</p>
      <label class="editor-field"
        >查阅用途<select class="editor-control" v-model="purpose" :disabled="pending">
          <option value="">请选择用途</option>
          <option value="verify">核对违规事实</option>
          <option value="risk">评估安全风险</option>
        </select></label
      >
      <Button type="button" :disabled="pending || !purpose" variant="outline" @click="access"
        >查看单条证据</Button
      >
    </template>
    <FeedbackNote :problem="problem" />
  </section>
</template>
