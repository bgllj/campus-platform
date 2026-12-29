<script setup lang="ts">
import { useRoute } from 'vue-router'
import { ArrowLeft } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import StatePanel from '@/components/ui/StatePanel.vue'

const route = useRoute()
</script>
<template>
  <div class="wrap page-section">
    <div class="mb-6 flex items-center gap-5">
      <h1>{{ route.meta.title }}</h1>
    </div>
    <StatePanel
      class="sheet"
      kind="missing"
      title="找不到这个地址"
      description="请检查链接，或回到首页重新选择。"
    >
      <Button variant="outline" as-child
        ><RouterLink to="/"><ArrowLeft aria-hidden="true" />返回首页</RouterLink></Button
      >
    </StatePanel>
  </div>
</template>
