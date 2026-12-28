<script setup lang="ts">
import { ref, watch } from 'vue'
import ClubIcon from './ClubIcon.vue'
const props = defineProps<{ src?: string | null }>()
const broken = ref(false)
watch(
  () => props.src,
  () => (broken.value = false),
)
</script>
<template>
  <span class="avatar" aria-hidden="true"
    ><img v-if="src && !broken" :src="src" alt="" @error="broken = true" /><ClubIcon
      v-else
      name="person"
  /></span>
</template>
<style scoped>
.avatar {
  border-radius: 50%;
  display: grid;
  place-items: center;
  overflow: hidden;
  flex: none;
  background: linear-gradient(145deg, #f4f7ff, #e2ebff);
  color: #354fa2;
  box-shadow: inset 0 0 0 1px #2347ab16;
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
