<script setup lang="ts">
import { reactive, computed } from 'vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { useTeamWrite, risky, warning } from '@/lib/teams'
const props = defineProps<{ id: string }>()
const emit = defineEmits<{ sent: [] }>()
const application = reactive({ intro: '', skills: '', reason: '' })
const { busy, problem, save } = useTeamWrite()
const risk = computed(() => Object.values(application).some(risky))
async function send() {
  if (risk.value || Object.values(application).some((t) => !t.trim())) {
    problem.value = risk.value ? warning : '请完整填写三项申请信息。'
    return
  }
  if (await save(`/api/v1/teams/${props.id}/applications`, application, 'POST', true)) emit('sent')
}
</script>
<template>
  <form class="grid gap-4" @submit.prevent="send">
    <h2>申请加入</h2>
    <p class="text-sm text-muted">仅你和当前队长可见。提交后等待审批，结果会发到站内通知。</p>
    <label
      class="editor-field"
      v-for="(label, k) in { intro: '个人介绍', skills: '技术能力', reason: '申请理由' }"
      :key="k"
      >{{ label
      }}<textarea
        v-model="application[k]"
        class="editor-control"
        rows="2"
        maxlength="1000"
        required
      />
    </label>
    <p class="text-sm" :class="risk ? 'text-destructive' : 'text-muted'">{{ warning }}</p>
    <FeedbackNote :problem="problem" />
    <Button :disabled="busy" type="submit">提交申请</Button>
  </form>
</template>
