<script setup lang="ts">
import { RefreshCw } from '@lucide/vue'
import ClubIcon from './ClubIcon.vue'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { useAccount, returnPath } from '@/lib/account'
import AccountAvatar from './AccountAvatar.vue'
import { Button } from './ui/button'

defineEmits<{ retry: [] }>()
const route = useRoute()
import { useChat } from '@/lib/chat'
const chat = useChat()
const account = useAccount()
const links = [
  { path: '/', label: '首页', icon: 'home' },
  { path: '/teams', label: '找队友', icon: 'team' },
  { path: '/tools', label: '找工具', icon: 'tool' },
] as const
const query = computed(() => ({ next: returnPath(route.path) }))
</script>
<template>
  <header class="site-header">
    <div class="wrap header-row">
      <RouterLink class="brand" to="/" aria-label="计算机协会首页"
        ><img src="/mark.svg?v=3" alt="" width="40" height="40" />计算机协会</RouterLink
      >
      <nav aria-label="主导航">
        <RouterLink
          v-for="link in links"
          :key="link.path"
          :to="link.path"
          :class="{
            'team-section':
              (link.path === '/tools' &&
                (route.path.startsWith('/tools/') ||
                  ['/me/tool-feedback', '/me/tool-submissions', '/admin/tools'].includes(
                    route.path,
                  ))) ||
              (link.path === '/teams' &&
                (route.path.startsWith('/teams/') ||
                  ['/me/teams', '/me/applications', '/me/reports', '/admin/teams'].includes(
                    route.path,
                  ))),
          }"
        >
          <ClubIcon :name="link.icon" />{{ link.label }}
        </RouterLink>
      </nav>
      <div class="account-actions">
        <template v-if="account.profile">
          <RouterLink
            to="/messages"
            class="icon-action"
            :aria-label="
              chat.unread
                ? '队伍群聊，' + (chat.unread > 99 ? '99+' : chat.unread) + ' 条未读'
                : '队伍群聊'
            "
            title="队伍群聊"
            ><ClubIcon name="chat" /><span
              v-if="chat.unread"
              class="count"
              data-testid="unread"
              :title="chat.unread + ' 条未读消息'"
              >{{ chat.unread > 99 ? '99+' : chat.unread }}</span
            ></RouterLink
          >
          <RouterLink
            to="/notifications"
            class="icon-action"
            :aria-label="
              chat.notifications
                ? '通知，' + (chat.notifications > 99 ? '99+' : chat.notifications) + ' 条未读'
                : '通知'
            "
            title="通知"
            ><ClubIcon name="bell" /><span
              v-if="chat.notifications"
              class="count"
              :title="chat.notifications + ' 条未读通知'"
              >{{ chat.notifications > 99 ? '99+' : chat.notifications }}</span
            ></RouterLink
          >
          <RouterLink
            class="profile-action"
            to="/me"
            :aria-label="account.profile.nickname + ' · 个人资料'"
            title="个人资料"
          >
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
  background: #fff;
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
  font-size: 20px;
  font-weight: 730;
  gap: 10px;
  letter-spacing: -0.02em;
  min-height: 44px;
  justify-self: start;
}
nav {
  gap: 4px;
}
nav a {
  position: relative;
  justify-content: center;
  gap: 8px;
  padding-inline: clamp(14px, 1.45vw, 24px);
  min-height: 44px;
  border-radius: 11px;
  font-size: 15px;
  font-weight: 550;
  color: var(--color-muted);
}
nav a:hover {
  background: var(--color-paper);
}
nav a:is([aria-current], .team-section) {
  color: var(--color-primary);
  font-weight: 650;
}
nav a:is([aria-current], .team-section)::after {
  position: absolute;
  content: '';
  width: 22px;
  height: 2px;
  border-radius: 1px;
  background: var(--color-primary);
  bottom: -5px;
}
nav svg {
  width: 20px;
  height: 20px;
  flex: none;
}
@media (min-width: 640px) and (hover: hover) and (prefers-reduced-motion: no-preference) {
  nav svg,
  .icon-action svg {
    transition: transform 0.2s ease;
  }
  nav a:hover svg,
  .icon-action:hover svg {
    transform: translateY(-1px) scale(1.08);
  }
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
  padding-inline: 24px;
  border-radius: 30px;
  background: var(--color-ink);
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
.count {
  position: absolute;
  top: 0;
  right: 0;
  font: 600 11px/16px system-ui;
  min-width: 16px;
  text-align: center;
  padding: 0 4px;
  color: white;
  background: var(--color-primary);
  border-radius: 16px;
  box-shadow: 0 0 0 2px white;
}
.icon-action {
  position: relative;
  border-radius: 50%;
}
.icon-action svg {
  width: 20px;
  height: 20px;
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
nav a:not([aria-current]):hover,
.login-link:hover,
.profile-action:hover,
.account-actions [aria-current] {
  color: var(--color-action);
}
@media (min-width: 640px) and (max-width: 900px) {
  nav a {
    font-size: 14px;
    padding-inline: clamp(6px, 1vw, 12px);
    gap: 5px;
  }
  nav svg {
    width: 18px;
    height: 18px;
  }
  nav {
    gap: 0;
  }
}
@media (min-width: 1024px) and (max-height: 850px) {
  .header-row {
    min-height: 68px;
  }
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
    background: #fff;
    gap: 0;
  }
  nav a {
    padding: 0;
    height: 65px;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }
  nav a:is([aria-current], .team-section) {
    color: var(--color-primary);
    background: transparent;
    box-shadow: none;
  }
  nav a:is([aria-current], .team-section)::after {
    border-radius: 0 0 3px 3px;
    top: 0;
    height: 3px;
    width: 32px;
  }
  nav a:focus-visible {
    outline-offset: -4px;
  }
  nav svg {
    width: 23px;
    height: 23px;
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
