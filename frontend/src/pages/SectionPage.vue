<script setup lang="ts">
import { useRoute } from 'vue-router'
import { ArrowLeft } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import { directories } from '@/lib/sections'
const route = useRoute()
const directory = directories.find((item) => item.to === route.path)
const sections: Record<string, [string, string]> = {
  tools: ['工具目录尚未开放', '开放后，可以在这里查找经协会审核的外部工具。'],
  messages: ['队伍群聊尚未开放', '开放后，只有队长和正式成员可以进入队伍群聊。'],
}
const section = sections[String(route.name)]
</script>
<template>
  <div class="wrap page-section">
    <div class="mb-6 flex items-center gap-5">
      <img v-if="directory" :src="directory.art" alt="" width="60" height="60" />
      <h1>{{ route.meta.title }}</h1>
    </div>
    <StatePanel
      class="sheet"
      :kind="section ? 'empty' : 'missing'"
      :title="section?.[0] ?? '找不到这个地址'"
      :description="section?.[1] ?? '请检查链接，或回到首页重新选择。'"
    >
      <Button variant="outline" as-child
        ><RouterLink to="/"><ArrowLeft aria-hidden="true" />返回首页</RouterLink></Button
      >
    </StatePanel>
  </div>
</template>
