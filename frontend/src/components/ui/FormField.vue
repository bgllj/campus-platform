<script setup lang="ts">
import type { Component } from 'vue'
defineOptions({ inheritAttrs: false })
defineProps<{ id: string; label: string; icon: Component; error?: string }>()
const value = defineModel<string>({ required: true })
</script>
<template>
  <div>
    <div class="field-heading">
      <label :for="id">{{ label }}</label><slot name="link" />
    </div>
    <div class="control" :class="{ invalid: error }">
      <component :is="icon" aria-hidden="true" />
      <input
        v-bind="$attrs"
        :id="id"
        v-model="value"
        :aria-invalid="!!error"
        :aria-describedby="error ? id + '-error' : undefined"
      />
      <slot />
    </div>
    <p v-if="error" :id="id + '-error'" role="alert" class="mt-2 text-sm text-destructive">
      {{ error }}
    </p>
  </div>
</template>
<style scoped>
.field-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 15px;
  font-weight: 600;
}
.control {
  display: flex;
  gap: 12px;
  padding-left: 16px;
  margin-top: 9px;
  align-items: center;
  min-height: 52px;
  border-radius: 10px;
  background: #fff;
  color: var(--color-muted);
  border: 1px solid var(--color-input);
  transition:
    border-color 0.14s,
    box-shadow 0.14s;
}
.control:focus-within {
  border-color: var(--color-action);
  box-shadow: 0 0 0 3px #ff763c42;
}
.control.invalid {
  border-color: var(--color-destructive);
}
.control input {
  flex: 1;
  width: 100%;
  min-width: 0;
  font-size: 16px;
  outline: none;
  height: 50px;
  color: var(--color-ink);
}
.control input:last-child {
  padding-right: 16px;
}
.control input::placeholder {
  color: var(--color-muted);
  font-size: 15px;
}
.control :deep(svg) {
  width: 19px;
  height: 19px;
  flex: none;
}
.control :slotted(button) {
  min-height: 44px;
  min-width: 44px;
  display: grid;
  place-items: center;
  flex: none;
}
</style>
