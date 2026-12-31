<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useAccount } from '@/lib/account'
const account = useAccount()
const links = ref<HTMLElement>()
onMounted(() => {
  const bar = links.value
  const active = bar?.querySelector<HTMLElement>('[aria-current]')
  if (bar && active && active.offsetLeft + active.offsetWidth > bar.clientWidth)
    bar.scrollLeft = active.offsetLeft - (bar.clientWidth - active.offsetWidth) / 2
})
</script>
<template>
  <div ref="links" class="tool-links">
    <RouterLink to="/tools">工具目录</RouterLink>
    <template v-if="account.profile?.role === 'admin'">
      <RouterLink to="/admin/tools">工具管理</RouterLink>
      <RouterLink to="/admin/tool-modules">工具模块管理</RouterLink>
    </template>
    <RouterLink to="/me/tool-submissions">我的投稿</RouterLink>
    <RouterLink to="/me/tool-feedback">我的反馈</RouterLink>
  </div>
</template>
<style scoped>
.tool-links {
  position: relative;
  display: flex;
  align-items: center;
  gap: clamp(10px, 4vw, 25px);
  font-size: 14px;
  color: var(--color-muted);
  overflow-x: auto;
  white-space: nowrap;
  scrollbar-width: thin;
}
.tool-links a {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  min-height: 44px;
}
.tool-links a:hover,
.tool-links [aria-current] {
  color: var(--color-action);
  font-weight: 600;
}
@media (max-width: 365px) {
  .tool-links {
    font-size: 13px;
    gap: 10px;
  }
}
</style>
