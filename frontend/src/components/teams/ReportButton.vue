<script setup lang="ts">
import { ref } from 'vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { useTeamWrite } from '@/lib/teams'
const props = defineProps<{ teamId: string; revision: number; commentId?: string }>()
const user = ref(false)
const panel = ref<HTMLDialogElement>(),
  explanation = ref('站外引流')
const { busy, problem, message, save } = useTeamWrite()
async function send() {
  if (
    await save(
      user.value ? '/api/v1/feedback' : '/api/v1/reports',
      {
        team_id: props.teamId,
        revision: props.revision,
        comment_id: props.commentId,
        explanation: explanation.value,
      },
      'POST',
      true,
    )
  )
    message.value = '已收到举报，可在我的举报查看进度。'
}
</script>
<template>
  <button
    type="button"
    class="min-h-11 text-sm text-muted hover:underline"
    @click="panel?.showModal()"
  >
    举报{{ commentId ? '评论' : '招募' }}
  </button>
  <dialog
    ref="panel"
    class="m-auto w-[min(90%,380px)] rounded-2xl p-6 text-ink shadow-dialog backdrop:bg-ink/40"
    aria-label="举报原因"
  >
    <form @submit.prevent="send" class="grid gap-4">
      <label v-if="!message" class="editor-field"
        >举报对象<select class="editor-control" v-model="user">
          <option :value="false">{{ commentId ? '这条评论' : '这条招募' }}</option>
          <option :value="true">发布者账号</option>
        </select></label
      >
      <label v-if="!message" class="editor-field"
        >举报原因<select class="editor-control" v-model="explanation">
          <option
            v-for="v in [
              '站外引流',
              '索要押金',
              '诱导转账',
              '外部联系方式',
              '垃圾广告',
              '其他违规',
            ]"
            :key="v"
          >
            {{ v }}
          </option>
        </select></label
      >
      <FeedbackNote :problem="problem" :message="message" />
      <div class="flex gap-3">
        <Button v-if="!message" type="submit" :disabled="busy">提交举报</Button>
        <Button variant="outline" type="button" @click="panel?.close()">关闭</Button>
      </div>
    </form>
  </dialog>
</template>
