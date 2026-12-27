<script setup lang="ts">
import {
  LoaderCircle,
  LockKeyhole,
  TriangleAlert,
  FolderOpen,
  RefreshCw,
  FileQuestion,
} from '@lucide/vue'
import { Button } from './button'
const icons = {
  loading: LoaderCircle,
  denied: LockKeyhole,
  error: TriangleAlert,
  empty: FolderOpen,
  missing: FileQuestion,
}
defineProps<{ kind: keyof typeof icons; title: string; description?: string; retry?: () => void }>()
</script>
<template>
  <div class="state-panel" :data-state="kind">
    <component
      :is="icons[kind]"
      class="state-symbol"
      :class="{ 'motion-safe:animate-spin': kind === 'loading' }"
      aria-hidden="true"
    />
    <div :role="kind === 'error' || kind === 'denied' ? 'alert' : 'status'">
      <p class="text-xl font-bold">{{ title }}</p>
      <p v-if="description" class="mt-2 text-muted">{{ description }}</p>
    </div>
    <Button v-if="retry" variant="outline" @click="retry"
      ><RefreshCw aria-hidden="true" />重新加载</Button
    >
    <slot />
  </div>
</template>
<style scoped>
.state-panel {
  display: grid;
  gap: 20px;
  justify-items: center;
  text-align: center;
  padding: clamp(40px, 7vw, 84px) 16px;
  overflow-wrap: anywhere;
}
.state-symbol {
  color: var(--color-action);
  width: 38px;
  height: 38px;
}
[data-state='error'] .state-symbol {
  color: var(--color-destructive);
}
</style>
