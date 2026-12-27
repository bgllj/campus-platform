<script setup lang="ts">
import { ref, watch } from 'vue'
import { UserRound } from '@lucide/vue'
const props = defineProps<{ src?: string | null }>()
const broken = ref(false)
watch(
  () => props.src,
  () => (broken.value = false),
)
</script>
<template>
  <span class="avatar" aria-hidden="true"
    ><img v-if="src && !broken" :src="src" alt="" @error="broken = true" /><UserRound v-else
  /></span>
</template>
<style scoped>
.avatar {
  border-radius: 50%;
  display: grid;
  place-items: center;
  overflow: hidden;
  flex: none;
  background: #f5ebd7;
}
.avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.avatar svg {
  width: 56%;
  height: 56%;
}
</style>
