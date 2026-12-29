<script setup lang="ts">
import { computed, watch, onUnmounted, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  MessageCircle,
  UsersRound,
  ArrowUpRight,
  ArrowLeft,
  ChevronRight,
  RefreshCw,
} from '@lucide/vue'
import { useChat } from '@/lib/chat'
import RoomPanel from '@/components/chat/RoomPanel.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import { Button } from '@/components/ui/button'
const chat = useChat(),
  route = useRoute(),
  router = useRouter()
const id = String(route.params.id || '')
const selected = computed(() => chat.rooms.find((r) => r.id === id))
watch(
  () => selected.value?.membership_id,
  () => {
    if (selected.value) chat.open(selected.value)
  },
  { immediate: true },
)
watch(
  () => chat.revoked,
  (reason) => {
    if (reason && id) void router.replace('/messages')
  },
)
onMounted(() => {
  if (!id) chat.leave()
  else if (!selected.value) void chat.refresh()
})
onUnmounted(() => {
  if (id === chat.selected) chat.leave()
})
</script>
<template>
  <div class="wrap workspace" :class="{ inside: id }">
    <aside class="directory">
      <div class="directory-title">
        <h1>队伍群聊</h1>
        <button type="button" class="refresh" aria-label="刷新群聊" @click="chat.refresh()">
          <RefreshCw aria-hidden="true" class="size-4" />
        </button>
      </div>
      <p class="network" :class="{ online: chat.status === 'ready' }" role="status">
        <i aria-hidden="true"></i
        >{{
          chat.status === 'ready'
            ? '已连接'
            : chat.status === 'connecting'
              ? '正在连接…'
              : '连接中断，正在重连…'
        }}
        <span v-if="chat.rooms.length"> · {{ chat.rooms.length }} 支队伍</span>
      </p>
      <p class="notice" v-if="chat.revoked" role="alert">{{ chat.revoked }}</p>
      <StatePanel
        v-if="chat.problem"
        kind="error"
        title="无法加载群聊"
        :description="chat.problem"
        :retry="chat.refresh"
      />
      <StatePanel v-else-if="chat.loading" kind="loading" title="正在加载…" />
      <div v-else-if="!chat.rooms.length" class="empty">
        <UsersRound class="size-8 text-action" aria-hidden="true" />
        <h2 class="text-lg">还没有队伍</h2>
        <p>创建队伍或通过入队申请后，<br />即可在这里与队友交流。</p>
        <Button as-child
          ><RouterLink to="/teams">找队友<ArrowUpRight aria-hidden="true" /></RouterLink
        ></Button>
      </div>
      <div v-else class="links">
        <RouterLink
          v-for="r in chat.rooms"
          :key="r.id"
          :to="'/messages/' + r.id"
          @click="chat.revoked = ''"
          class="room-link"
        >
          <span class="symbol" aria-hidden="true">{{ Array.from(r.title)[0] }}</span>
          <span class="min-w-0"
            ><strong class="block truncate">{{ r.title }}</strong>
            <span class="mt-1 block text-sm text-muted"
              >{{ r.member_count }} 人 · {{ r.captain ? '我是队长' : '正式队员' }}</span
            >
          </span>
          <span class="unread" v-if="r.unread" :aria-label="r.unread + ' 条未读'">{{
            r.unread > 99 ? '99+' : r.unread
          }}</span>
          <ChevronRight class="size-4 text-muted" v-else aria-hidden="true" />
        </RouterLink>
      </div>
    </aside>
    <RoomPanel
      v-if="selected && chat.room?.id === id"
      :room="selected"
      :key="selected.membership_id"
    />
    <section v-else class="welcome">
      <StatePanel v-if="id && chat.loading" kind="loading" title="正在核对群聊权限…" />
      <StatePanel
        v-else-if="id"
        kind="denied"
        :title="chat.problem || '群聊不可用'"
        description="只有队长和当前正式成员可进入。"
        :retry="chat.refresh"
      >
        <Button as-child variant="outline"
          ><RouterLink to="/messages"
            ><ArrowLeft aria-hidden="true" />返回群聊列表</RouterLink
          ></Button
        >
      </StatePanel>
      <template v-else>
        <span class="mark"><MessageCircle aria-hidden="true" /></span>
        <h2>{{ chat.rooms.length ? '选择一支队伍，开始交流' : '和队友一起推进项目' }}</h2>
        <p>群聊仅对当前队员开放，消息保留 90 天。</p>
        <RouterLink
          to="/me/teams"
          class="inline-flex items-center gap-1 font-semibold text-action min-h-11"
          >我的队伍 <ArrowUpRight aria-hidden="true" class="size-4"
        /></RouterLink>
      </template>
    </section>
  </div>
</template>
<style scoped>
.workspace {
  height: calc(100dvh - 126px);
  margin-top: 24px;
  min-height: 360px;
  display: grid;
  grid-template-columns: clamp(265px, 28vw, 325px) minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  border: 1px solid var(--color-line);
  border-radius: 20px;
  overflow: hidden;
  box-shadow: 0 10px 40px -22px #2635722b;
}
.directory {
  overflow: auto;
  padding: 20px 14px;
  border-right: 1px solid var(--color-line);
}
.directory-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 9px;
}
.directory-title h1 {
  font-size: 23px;
}
.refresh {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  color: var(--color-muted);
}
.network {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--color-muted);
  font-size: 13px;
  margin: 0 10px 18px;
}
.network i {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #c49034;
}
.network.online i {
  background: #00825d;
}
.notice {
  color: var(--color-destructive);
  padding: 10px;
  font-size: 14px;
}
.links {
  display: grid;
  gap: 6px;
}
.room-link {
  display: grid;
  gap: 12px;
  align-items: center;
  grid-template-columns: 44px 1fr auto;
  border-radius: 14px;
  padding: 13px 10px;
  overflow: hidden;
}
.room-link:hover {
  background: var(--color-paper);
}
.room-link[aria-current] {
  background: var(--color-accent);
  color: var(--color-action);
}
.symbol,
.unread,
.mark {
  display: grid;
  place-items: center;
  background: var(--color-primary);
  color: white;
  font-weight: 650;
}
.symbol {
  width: 44px;
  height: 44px;
  border-radius: 14px;
  background: linear-gradient(145deg, #416dff, #2345dd);
  font-size: 19px;
}
.unread {
  font-size: 12px;
  min-width: 22px;
  height: 22px;
  border-radius: 12px;
  padding: 0 6px;
}
.empty,
.welcome {
  display: flex;
  flex-direction: column;
  justify-content: center;
  align-items: center;
  gap: 12px;
  text-align: center;
  padding: 20px;
}
.empty {
  margin-top: 40px;
}
.welcome {
  background: radial-gradient(ellipse at 50% 40%, #ebf2ff 0, transparent 65%), #f8faff;
}
.welcome h2 {
  font-size: 22px;
}
.empty p,
.welcome p {
  font-size: 14px;
  color: var(--color-muted);
}
.mark {
  width: 70px;
  height: 70px;
  border-radius: 22px;
  margin-bottom: 10px;
  box-shadow: 0 9px 24px #244ded26;
}
.mark svg {
  width: 34px;
  height: 34px;
}
@media (max-width: 800px) {
  .workspace {
    width: 100%;
    margin: 0;
    height: calc(100dvh - 67px);
    grid-template-columns: minmax(0, 1fr);
    border: none;
    box-shadow: none;
    border-radius: 0;
    min-height: 0;
  }
  .directory {
    border: none;
    padding-top: 10px;
  }
  .inside .directory,
  .workspace:not(.inside) .welcome {
    display: none;
  }
}
@media (max-width: 639px) {
  .workspace {
    height: calc(100dvh - 133px - env(safe-area-inset-bottom));
  }
  .room-link {
    border-bottom: 1px solid var(--color-line);
    border-radius: 0;
  }
}
</style>
