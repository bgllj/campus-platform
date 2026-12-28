<script setup lang="ts">
import { Button } from '@/components/ui/button'
defineProps<{ more: boolean }>()
const page = defineModel<number>({ required: true })
</script>
<template>
  <div v-if="more || page > 1" class="flex items-center justify-center gap-3 text-sm">
    <Button size="sm" variant="outline" :disabled="page === 1" @click="page--">上一页</Button>
    <span>第 {{ page }} 页</span>
    <Button size="sm" variant="outline" :disabled="!more" @click="page++">下一页</Button>
  </div>
</template>
