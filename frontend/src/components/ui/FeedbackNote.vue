<script setup lang="ts">
import { CircleCheck, TriangleAlert } from '@lucide/vue'
defineProps<{ problem?: string; message?: string }>()
</script>
<template>
  <p v-if="problem" class="notice bad" role="alert">
    <TriangleAlert aria-hidden="true" />{{ problem }}
  </p>
  <p v-else-if="message" class="notice" role="status">
    <CircleCheck aria-hidden="true" />{{ message }}
  </p>
</template>
<style scoped>
.notice {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  background: #e8f6ed;
  color: var(--color-success);
  border-radius: 8px;
  font-size: 14px;
  padding: 12px 16px;
  overflow-wrap: anywhere;
}
.notice svg {
  width: 18px;
  height: 18px;
  flex: none;
  margin-top: 2px;
}
.bad {
  background: #fff1ee;
  color: var(--color-destructive);
}
</style>
