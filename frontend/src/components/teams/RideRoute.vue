<script setup lang="ts">
import { ArrowLeftRight } from '@lucide/vue'
const origin = defineModel<string>('origin', { required: true })
const destination = defineModel<string>('destination', { required: true })
defineProps<{ required?: boolean; disabled?: boolean }>()
function swap() {
  const start = origin.value
  origin.value = destination.value
  destination.value = start
}
</script>
<template>
  <div class="grid min-w-0 grid-cols-[minmax(0,1fr)_44px_minmax(0,1fr)] items-end gap-1">
    <label class="editor-field min-w-0"
      ><span class="flex items-center gap-2"
        ><span class="size-2 rounded-full bg-primary"></span>出发地</span
      >
      <input
        class="editor-control"
        v-model="origin"
        maxlength="24"
        :required="required"
        :disabled="disabled"
        :placeholder="required ? '如学校东门' : '不限'"
      />
    </label>
    <button
      type="button"
      aria-label="交换出发地和目的地"
      :disabled="disabled"
      class="grid size-11 place-items-center rounded-full text-action hover:bg-accent disabled:text-muted"
      @click="swap"
    >
      <ArrowLeftRight class="size-5" aria-hidden="true" />
    </button>
    <label class="editor-field min-w-0"
      ><span class="flex items-center gap-2"
        ><span class="size-2 rounded-full bg-success"></span>目的地</span
      >
      <input
        class="editor-control"
        v-model="destination"
        maxlength="24"
        :required="required"
        :disabled="disabled"
        :placeholder="required ? '如高铁站' : '不限'"
      />
    </label>
  </div>
</template>
