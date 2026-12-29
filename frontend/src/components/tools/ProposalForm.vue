<script setup lang="ts">
import { ref } from 'vue'
import { Send } from '@lucide/vue'
import { useWrite } from '@/lib/collection'
import { publicUrl, type Proposal } from '@/lib/tools'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
const props = defineProps<{ item?: Proposal }>()
const emit = defineEmits<{ sent: [] }>()
const name = ref(props.item?.name ?? ''),
  url = ref(props.item?.url ?? ''),
  experience = ref(props.item?.experience ?? '')
const { save, problem, busy } = useWrite()
async function submit() {
  if (!name.value.trim() || !experience.value.trim()) {
    problem.value = '请填写工具名称和使用体验。'
    return
  }
  if (!publicUrl(url.value)) {
    problem.value = '请填写公开的 HTTPS 工具原址，移除账号、密钥或访问凭据。'
    return
  }
  const data = {
    name: name.value.trim(),
    url: url.value.trim(),
    experience: experience.value.trim(),
    version: props.item?.version,
  }
  const id = props.item
    ? await save(`/api/v1/me/tool-submissions/${props.item.id}`, data, 'PUT')
    : await save('/api/v1/tool-submissions', data, 'POST', true)
  if (id) emit('sent')
}
</script>
<template>
  <form class="grid gap-4" @submit.prevent="submit" @input="problem = ''">
    <label class="editor-field"
      >工具名称<input
        required
        class="editor-control"
        v-model="name"
        maxlength="60"
        placeholder="例如，JSON 格式化工具"
    /></label>
    <label class="editor-field"
      >工具原址<input
        required
        class="editor-control"
        type="url"
        maxlength="1200"
        v-model="url"
        placeholder="https://"
        autocapitalize="off"
        spellcheck="false"
    /></label>
    <label class="editor-field"
      >使用体验<textarea
        required
        rows="3"
        class="editor-control"
        v-model="experience"
        maxlength="500"
        placeholder="用它解决了什么问题？有什么使用建议？"
      ></textarea>
    </label>
    <p class="text-sm text-muted">
      请使用公开的官方链接，勿包含账号、访问密钥或个人联系方式。投稿经审核后收录。
    </p>
    <FeedbackNote :problem="problem" />
    <Button type="submit" :disabled="busy"
      ><Send aria-hidden="true" />{{ item ? '重新提交' : '提交推荐' }}</Button
    >
  </form>
</template>
