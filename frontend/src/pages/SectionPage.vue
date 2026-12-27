<script setup lang="ts">
import { useRoute } from 'vue-router'
import { ArrowLeft } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'
import { directories } from '@/lib/sections'
const route = useRoute()
const directory = directories.find((item) => item.to === route.path)
const sections: Record<string, [string, string]> = {
  teams: ['组队招募尚未开放', '开放后，可以在这里找比赛队友、项目搭档和学习小组。'],
  tools: ['工具目录尚未开放', '开放后，可以在这里查找经协会审核的外部工具。'],
  notifications: ['通知功能尚未开放', '开放后，可以在这里查看组队申请的处理结果。'],
  messages: ['队伍群聊尚未开放', '开放后，只有队长和正式成员可以进入队伍群聊。'],
}
const section = sections[String(route.name)]
</script>
<template>
  <div class="wrap page-section">
    <div class="mb-6 flex items-center gap-5">
      <img v-if="directory" :src="directory.art" alt="" width="100" height="78" />
      <h1>{{ route.meta.title }}</h1>
    </div>
    <div
      v-if="route.name === 'teams' && typeof route.query.q === 'string' && route.query.q"
      class="mb-5 flex flex-wrap items-center gap-3 text-muted"
    >
      <span class="wrap-anywhere">备赛关键词 · {{ route.query.q.slice(0, 40) }}</span>
      <RouterLink class="inline-flex min-h-11 items-center text-action underline" to="/teams"
        >清空关键词</RouterLink
      >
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
