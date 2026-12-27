<script setup lang="ts">
import { ref, computed } from 'vue'
import { Link2, Copy, X } from '@lucide/vue'
import { Button } from './ui/button'
const props = defineProps<{ id: string; form: boolean }>()
const dialog = ref<HTMLDialogElement>()
const field = ref<HTMLInputElement>()
const message = ref('')
const url = computed(() => new URL('/activities/' + props.id, window.location.origin).href)
function show() {
  message.value = ''
  dialog.value?.showModal()
}
async function copy() {
  try {
    await navigator.clipboard.writeText(url.value)
    message.value = '链接已复制。'
  } catch {
    field.value?.focus()
    field.value?.select()
    message.value = '请复制已选中的链接。'
  }
}
</script>
<template>
  <Button variant="outline" type="button" aria-haspopup="dialog" @click="show"
    ><Link2 aria-hidden="true" />{{ form ? '分享填写链接' : '分享活动' }}</Button
  >
  <dialog ref="dialog" class="share sheet shadow-dialog" aria-label="分享活动链接">
    <div class="flex items-center justify-between gap-2">
      <h2>{{ form ? '表单填写链接' : '活动链接' }}</h2>
      <Button
        variant="ghost"
        size="icon"
        type="button"
        aria-label="关闭分享"
        @click="dialog?.close()"
        ><X aria-hidden="true"
      /></Button>
    </div>
    <p class="my-3 text-sm text-muted">
      {{
        form
          ? '同学可通过链接查看活动，登录后在报名时间内填写。'
          : '链接指向本站活动详情，报名入口按时间开放。'
      }}
    </p>
    <input
      ref="field"
      class="editor-control mb-4"
      readonly
      aria-label="活动分享地址"
      :value="url"
      @focus="field?.select()"
    />
    <Button type="button" @click="copy"><Copy aria-hidden="true" />复制链接</Button>
    <p role="status" class="mt-2 text-sm text-success">{{ message }}</p>
  </dialog>
</template>
<style scoped>
.share {
  margin: auto;
  width: min(calc(100% - 32px), 510px);
  padding: 24px;
  color: var(--color-ink);
}
.share::backdrop {
  background: #17262070;
}
</style>
