<script setup lang="ts">
import { localInput, toUTC } from '@/lib/club'
const model = defineModel<string | null>({ required: true })
function update(event: Event) {
  const value = (event.target as HTMLInputElement).value
  model.value = value && Number.isFinite(Date.parse(value + '+08:00')) ? toUTC(value) : ''
}
</script>
<template>
  <input
    type="datetime-local"
    class="editor-control"
    :value="localInput(model)"
    required
    min="1970-01-01T08:00"
    max="2099-12-31T23:59"
    @change="update"
  />
</template>
