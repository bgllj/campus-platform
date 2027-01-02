<script setup lang="ts">
import { reactive, computed } from 'vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { useTeamWrite, risky, warning } from '@/lib/teams'
const props = defineProps<{ id: string; rideRevision?: number }>()
const emit = defineEmits<{ sent: [] }>()
const application = reactive({ intro: '', skills: '', reason: '' })
const { busy, problem, save } = useTeamWrite()
const risk = computed(() => Object.values(application).some(risky))
async function send() {
  if (risk.value || Object.values(application).some((t) => !t.trim())) {
    problem.value = risk.value ? warning : '请完整填写三项申请信息。'
    return
  }
  if (
    await save(
      `/api/v1/teams/${props.id}/applications`,
      { ...application, ride_revision: props.rideRevision },
      'POST',
      true,
    )
  )
    emit('sent')
}
</script>
<template>
  <form class="grid gap-4" @submit.prevent="send">
    <h2>{{ rideRevision ? '申请同行' : '申请加入' }}</h2>
    <p class="text-sm text-muted">仅你和当前队长可见。提交后等待审批，结果会发到站内通知。</p>
    <label
      class="editor-field"
      v-for="(label, k) in rideRevision
        ? { intro: '个人介绍', skills: '行李情况', reason: '同行留言' }
        : { intro: '个人介绍', skills: '技术能力', reason: '申请理由' }"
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
    <label v-if="rideRevision" class="flex min-h-11 items-center gap-2 text-sm"
      ><input type="checkbox" class="size-5 accent-primary" required />已核对路线、时间和费用，申请
      1 个座位</label
    >
    <FeedbackNote :problem="problem" />
    <Button :disabled="busy" type="submit">提交申请</Button>
  </form>
</template>
