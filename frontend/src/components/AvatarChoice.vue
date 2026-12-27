<script setup lang="ts">
const consent = defineModel<boolean>({ required: true })
defineProps<{ disabled?: boolean }>()
</script>
<template>
  <label class="flex cursor-pointer items-start gap-3 text-sm font-semibold">
    <input
      id="consent"
      v-model="consent"
      type="checkbox"
      :disabled="disabled"
      class="mt-0.5 size-4.5 shrink-0 accent-action"
    />
    <span
      >允许使用 QQ 头像<span class="mt-1 block text-sm leading-relaxed font-normal text-muted"
        >服务器将向 QQ 获取并缓存头像。可随时撤回，未授权或获取失败时使用默认头像。</span
      ></span
    >
  </label>
</template>
