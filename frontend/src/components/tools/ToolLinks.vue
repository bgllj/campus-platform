<script setup lang="ts">
import { useAccount } from '@/lib/account'
const account = useAccount()
</script>
<template>
  <div class="tool-links">
    <RouterLink to="/tools">工具目录</RouterLink>
    <RouterLink to="/me/tool-submissions">我的投稿</RouterLink>
    <RouterLink to="/me/tool-feedback">我的反馈</RouterLink>
    <RouterLink v-if="account.profile?.role === 'admin'" to="/admin/tools">工具管理</RouterLink>
  </div>
</template>
<style scoped>
.tool-links {
  display: flex;
  align-items: center;
  gap: clamp(10px, 4vw, 25px);
  font-size: 14px;
  color: var(--color-muted);
  flex-wrap: wrap;
  row-gap: 0;
}
.tool-links a {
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
