<script setup lang="ts">
import { Home, UsersRound, Wrench, MessageCircle, Bell, RefreshCw } from '@lucide/vue'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { useAccount, returnPath } from '@/lib/account'
import AccountAvatar from './AccountAvatar.vue'
import { Button } from './ui/button'

defineEmits<{ retry: [] }>()
const route = useRoute()
const account = useAccount()
const links = [
  { path: '/', label: '首页', icon: Home },
  { path: '/teams', label: '找队友', icon: UsersRound },
  { path: '/tools', label: '找工具', icon: Wrench },
]
const query = computed(() => ({ next: returnPath(route.path) }))
</script>
<template>
  <header class="site-header">
    <div class="wrap header-row">
      <RouterLink class="brand" to="/" aria-label="计算机协会首页"
        ><img src="/mark.svg" alt="" width="38" height="38" />计算机协会</RouterLink
      >
      <nav aria-label="主导航">
        <RouterLink v-for="link in links" :key="link.path" :to="link.path">
          <component :is="link.icon" aria-hidden="true" />{{ link.label }}
        </RouterLink>
      </nav>
      <div class="account-actions">
        <template v-if="account.profile">
          <RouterLink to="/messages" class="icon-action" aria-label="队伍群聊" title="队伍群聊"
            ><MessageCircle aria-hidden="true"
          /></RouterLink>
          <RouterLink to="/notifications" class="icon-action" aria-label="通知" title="通知"
            ><Bell aria-hidden="true"
          /></RouterLink>
          <RouterLink class="profile-action" to="/me" aria-label="个人资料" title="个人资料">
            <AccountAvatar :src="account.profile.avatar_path" class="size-9" /><span
              class="truncate"
              >{{ account.profile.nickname }}</span
            >
          </RouterLink>
        </template>
        <Button v-else-if="account.errorMessage" size="sm" variant="ghost" @click="$emit('retry')"
          ><RefreshCw aria-hidden="true" />重试登录状态</Button
        >
        <template v-else-if="account.state === 'ready'">
          <RouterLink class="login-link" :to="{ path: '/login', query }">登录</RouterLink>
          <Button as-child size="sm"
            ><RouterLink :to="{ path: '/register', query }">注册</RouterLink></Button
          >
        </template>
        <span
          v-else
          class="h-9 w-24 rounded-lg bg-accent motion-safe:animate-pulse"
          aria-label="正在确认登录状态"
          role="img"
        />
      </div>
    </div>
  </header>
</template>
<style scoped>
.site-header {
  background: #fffef9;
  border-bottom: 1px solid var(--color-line);
}
.header-row {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  min-height: 76px;
}
.brand,
.account-actions,
.profile-action,
nav,
nav a,
.login-link,
.icon-action {
  display: flex;
  align-items: center;
}
.brand {
  font-size: 21px;
  font-weight: 800;
  gap: 10px;
  letter-spacing: 0.03em;
  min-height: 44px;
  justify-self: start;
}
nav {
  align-self: stretch;
  gap: clamp(20px, 3vw, 46px);
}
nav a {
  position: relative;
  justify-content: center;
  min-width: 52px;
  height: 100%;
  font-size: 16px;
  font-weight: 600;
  color: var(--color-muted);
}
nav a[aria-current] {
  color: var(--color-ink);
  font-weight: 750;
}
nav a::after {
  content: '';
  position: absolute;
  bottom: 0;
  width: 26px;
  height: 3px;
  background: var(--color-primary);
  border-radius: 3px 3px 0 0;
  transform: scaleX(0);
  transition: transform 0.2s ease;
}
nav a[aria-current]::after,
nav a:hover::after,
nav a:focus-visible::after {
  transform: scaleX(1);
}
nav svg {
  display: none;
}
.account-actions {
  justify-self: end;
  gap: 6px;
  font-weight: 600;
}
.account-actions > a {
  min-height: 44px;
}
.account-actions > a:last-child:not(.profile-action) {
  font-size: 15px;
  padding-inline: 22px;
}
.icon-action,
.login-link {
  justify-content: center;
  min-width: 44px;
}
.login-link {
  padding-inline: 14px;
  font-size: 15px;
}
.icon-action {
  border-radius: 50%;
}
.icon-action svg {
  width: 21px;
  height: 21px;
}
.icon-action:hover,
.icon-action[aria-current] {
  background: var(--color-accent);
}
.profile-action {
  gap: 8px;
  font-size: 14px;
  max-width: 156px;
  margin-left: 8px;
}
nav a:hover,
.login-link:hover,
.profile-action:hover,
.account-actions [aria-current] {
  color: var(--color-action);
}
@media (max-width: 900px) {
  .profile-action > span:last-child {
    display: none;
  }
  .profile-action {
    justify-content: center;
    min-width: 44px;
    margin: 0;
  }
  .account-actions {
    gap: 0;
  }
  .header-row {
    min-height: 66px;
  }
  .brand {
    gap: 8px;
    font-size: 18px;
  }
  .brand img {
    width: 32px;
    height: 32px;
  }
  .account-actions > a:last-child:not(.profile-action) {
    padding-inline: 16px;
  }
}
@media (max-width: 639px) {
  .header-row {
    display: flex;
    justify-content: space-between;
    gap: 4px;
  }
  nav {
    position: fixed;
    inset: auto 0 0;
    z-index: 20;
    padding-bottom: env(safe-area-inset-bottom);
    border-top: 1px solid var(--color-line);
    background: #fffefa;
    gap: 0;
  }
  nav a {
    height: 65px;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }
  nav a[aria-current] {
    color: var(--color-action);
  }
  nav a::after {
    top: 0;
    height: 3px;
    width: 32px;
  }
  nav a:focus-visible {
    outline-offset: -4px;
  }
  nav svg {
    display: block;
    width: 22px;
    height: 22px;
  }
  .login-link {
    padding-inline: 12px;
  }
}
@media (max-width: 359px) {
  .brand {
    font-size: 16px;
    gap: 5px;
  }
  .account-actions button {
    padding-inline: 3px;
  }
}
</style>
