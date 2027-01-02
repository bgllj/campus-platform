<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAccount, returnPath } from '@/lib/account'
import { usePointerLight } from './lib/pointerLight'
import { useChat } from '@/lib/chat'
import SiteHeader from '@/components/SiteHeader.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import { Activity } from '@lucide/vue'

usePointerLight()
const route = useRoute()
const router = useRouter()
const account = useAccount()
const chat = useChat()
watch(
  () => account.profile?.csrf_token,
  () => chat.start(),
  { immediate: true, flush: 'sync' },
)
function hideChat() {
  chat.stop()
}
const content = ref<HTMLElement>()
const restricted = computed(() => route.meta.member === true)
const waiting = computed(() => account.state === 'pending' || account.state === 'unknown')
let channel: BroadcastChannel | undefined

async function sync(background = false) {
  const hadSession = !!account.profile
  const path = route.path
  if (!(await account.restore(background)) || route.path !== path) return
  if (restricted.value && account.state === 'ready' && !account.profile) {
    account.note = hadSession ? '登录已失效，请重新登录。' : '请先登录后继续。'
    await router.replace({ path: '/login', query: { next: path } })
  } else if (route.name === 'login' && account.profile) {
    await router.replace(returnPath(route.query.next))
  }
}
function refresh() {
  if (document.visibilityState === 'visible' && route.name !== 'reset' && route.name !== 'register')
    void sync(true)
}
function reauthenticate() {
  void sync().then(() => {
    if (account.profile && chat.status === 'disconnected') chat.start()
  })
}
function onShow(e: PageTransitionEvent) {
  if (e.persisted) {
    reauthenticate()
  }
}
watch(
  () => route.path,
  (_, previous) => {
    document.title = route.meta.title + ' · 计算机协会'
    if (
      previous === '/login' ||
      restricted.value ||
      route.name === 'login' ||
      account.state === 'unknown' ||
      account.state === 'pending'
    )
      void sync()
    if (previous) void nextTick(() => content.value?.focus({ preventScroll: true }))
  },
  { immediate: true },
)
onMounted(() => {
  document.addEventListener('visibilitychange', refresh)
  window.addEventListener('session-revoked', reauthenticate)
  window.addEventListener('pageshow', onShow)
  window.addEventListener('pagehide', hideChat)
  if (typeof BroadcastChannel !== 'undefined') {
    channel = new BroadcastChannel('association-session')
    channel.onmessage = refresh
  }
})
onUnmounted(() => {
  channel?.close()
  window.removeEventListener('pagehide', hideChat)
  chat.stop()
  document.removeEventListener('visibilitychange', refresh)
  window.removeEventListener('session-revoked', reauthenticate)
  window.removeEventListener('pageshow', onShow)
})
</script>
<template>
  <div :class="{ 'site-frame': !route.meta.auth }">
    <a href="#content" class="skip" @click.prevent="content?.focus()">跳到主要内容</a>
    <SiteHeader v-if="!route.meta.auth" @retry="sync()" />
    <main id="content" ref="content" tabindex="-1">
      <div v-if="restricted && (waiting || !account.profile)" class="wrap">
        <StatePanel
          v-if="account.errorMessage"
          :kind="account.state === 'denied' ? 'denied' : 'error'"
          :title="account.state === 'denied' ? '没有访问权限' : '暂时无法确认登录状态'"
          :description="account.errorMessage"
          :retry="() => sync()"
        />
        <StatePanel v-else kind="loading" title="正在确认登录状态" />
      </div>
      <div
        class="wrap"
        v-else-if="
          (route.meta.admin && !account.isAdmin) || (route.meta.superOnly && !account.isSuper)
        "
      >
        <StatePanel
          kind="denied"
          title="没有访问权限"
          :description="
            route.meta.superOnly ? '仅超级管理员可访问此页面。' : '仅协会管理员可访问此页面。'
          "
        />
      </div>
      <RouterView v-else v-slot="{ Component }">
        <component
          :is="Component"
          :key="
            restricted || route.name === 'team'
              ? route.path + account.profile?.id
              : route.meta.auth
                ? 'auth'
                : route.path
          "
        />
      </RouterView>
    </main>
    <footer v-if="!route.meta.auth && route.name !== 'messages'" class="site-footer">
      <div class="wrap flex items-center justify-between">
        <span>© 计算机协会</span>
        <RouterLink to="/dev" class="inline-flex min-h-11 items-center gap-2 hover:underline"
          ><Activity class="size-4" aria-hidden="true" />服务状态</RouterLink
        >
      </div>
    </footer>
  </div>
</template>
