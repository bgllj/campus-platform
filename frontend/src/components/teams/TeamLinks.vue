<script setup lang="ts">
import { useAccount } from '@/lib/account'
const account = useAccount()
</script>
<template>
  <div
    class="flex overflow-x-auto whitespace-nowrap sm:flex-wrap gap-x-4 sm:gap-x-5 text-sm font-semibold text-muted"
  >
    <RouterLink
      class="inline-flex min-h-11 items-center hover:text-action"
      v-for="(title, path) in {
        '/teams': '全部招募',
        '/me/teams': '我的队伍',
        '/me/applications': '我的申请',
        '/me/reports': '我的举报',
      }"
      :key="path"
      :to="path"
      exact-active-class="text-action"
      >{{ title }}</RouterLink
    >
    <RouterLink
      v-if="account.profile?.role === 'admin'"
      class="inline-flex min-h-11 items-center text-action"
      to="/admin/teams"
      >组队审核</RouterLink
    >
  </div>
</template>
