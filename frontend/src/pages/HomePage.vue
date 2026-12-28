<script setup lang="ts">
import { ref } from 'vue'
import { ArrowRight, ArrowUpRight, ArrowDown } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { directories } from '@/lib/sections'
import SignalBackdrop from '@/components/SignalBackdrop.vue'
import TerminalArt from '@/components/TerminalArt.vue'
import { useResource, safeLink, type Club } from '@/lib/club'
import ActivityFeed from '@/components/ActivityFeed.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
const info = ref<HTMLElement>()
const { data: club, error, load } = useResource<Club>('/api/v1/club')
function join() {
  info.value?.focus({ preventScroll: true })
  info.value?.scrollIntoView({ block: 'center' })
}
</script>
<template>
  <section class="intro" data-light="scene" aria-labelledby="club">
    <SignalBackdrop />
    <div class="wrap lead">
      <div class="pitch">
        <div class="hello" lang="en"><span aria-hidden="true">&gt;</span> Hello, World!</div>
        <h1 id="club">计算机协会<span aria-hidden="true"></span></h1>
        <p class="wrap-anywhere whitespace-pre-line">
          {{ club?.directions || '编程学习 · 项目开发 · 组队参赛' }}<br />{{
            club?.intro || (error ? '协会资料暂时无法加载。' : '正在加载协会资料…')
          }}
        </p>
        <Button size="lg" @click="join">加入协会<ArrowDown aria-hidden="true" /></Button>
      </div>
      <TerminalArt class="terminal" />
    </div>
  </section>
  <ActivityFeed :channel="club?.channel" />
  <section aria-label="探索入口" class="wrap destinations">
    <RouterLink
      v-for="item in directories"
      :key="item.to"
      :to="item.to"
      class="destination"
      data-light="card"
    >
      <img :src="item.art" alt="" width="154" height="120" />
      <div>
        <h2>{{ item.title }}</h2>
        <p>{{ item.description }}</p>
      </div>
      <ArrowRight class="arrow" aria-hidden="true" />
    </RouterLink>
  </section>
  <section
    id="join"
    ref="info"
    class="wrap sheet join wrap-anywhere"
    tabindex="-1"
    aria-labelledby="join-title"
  >
    <h2 id="join-title" class="mb-3">{{ club?.recruiting ? '加入协会' : '了解下次招新' }}</h2>
    <StatePanel
      v-if="error"
      kind="error"
      title="协会资料加载失败"
      :description="error"
      :retry="load"
    />
    <template v-else-if="club">
      <p class="whitespace-pre-line">{{ club.steps }}</p>
      <div class="mt-4 flex flex-wrap items-center gap-x-4 gap-y-1">
        <span class="font-semibold">{{ club.channel }}</span>
        <Button v-if="safeLink(club.channel_url)" as-child variant="outline"
          ><a :href="safeLink(club.channel_url)" target="_blank" rel="noopener noreferrer"
            >查看官方通知<ArrowUpRight aria-hidden="true" /></a
        ></Button>
      </div>
      <p class="mt-3 text-sm text-muted">
        网站账号和协会会员身份相互独立。请勿提交学号或身份证号。
      </p>
    </template>
    <p v-else role="status">正在加载入会说明…</p>
  </section>
</template>
<style scoped>
.intro {
  position: relative;
  overflow: clip;
  isolation: isolate;
  border-bottom: 1px solid #dbddd0;
}
.lead {
  display: grid;
  align-items: center;
  grid-template-columns: 1fr 1fr;
  gap: 24px;
  padding-block: clamp(36px, 3.6vw, 54px);
}
.hello {
  display: flex;
  align-items: center;
  gap: 10px;
  font: 700 clamp(18px, 1.65vw, 24px)/1.3 var(--font-mono);
  letter-spacing: -0.035em;
}
.hello span {
  color: var(--color-action);
}
.pitch h1 {
  font-size: clamp(48px, 5.65vw, 82px);
  letter-spacing: -0.045em;
  font-weight: 850;
  line-height: 1.25;
  margin: 13px 0 18px;
}
.pitch h1 span {
  display: inline-block;
  width: 0.43em;
  height: 0.105em;
  margin-left: 0.13em;
  background: var(--color-primary);
}
.pitch p {
  font-size: clamp(16px, 1.35vw, 19px);
  color: #48554b;
  line-height: 1.85;
  margin-bottom: 32px;
  text-wrap: pretty;
}
.pitch button {
  gap: 22px;
}
.pitch button svg {
  transition: transform 0.2s;
}
@media (prefers-reduced-motion: no-preference) and (hover: hover) and (pointer: fine) and (min-width: 761px) and (forced-colors: none) {
  .pitch button:hover svg {
    transform: translateY(3px);
  }
  .intro[data-lit] h1 span {
    animation: caret 1.25s steps(1) 2;
  }
  @keyframes caret {
    50% {
      opacity: 0.27;
    }
  }
}
.terminal {
  width: 100%;
  height: auto;
  max-width: 474px;
  justify-self: center;
}
.destinations {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 24px;
  padding-block: clamp(34px, 4vw, 60px);
}
.destination {
  display: flex;
  gap: clamp(16px, 2vw, 32px);
  align-items: center;
  padding: 28px 32px 28px 24px;
  border: 1px solid #d4d7cb;
  background: #fffefa;
  border-radius: 12px;
  transition:
    transform 0.2s,
    box-shadow 0.2s,
    border-color 0.2s;
}
.destination img {
  width: 29%;
  max-width: 142px;
  height: auto;
  flex: none;
}
.destination h2 {
  font-size: clamp(22px, 2vw, 28px);
}
.destination p {
  font-size: 16px;
  color: var(--color-muted);
  margin-top: 8px;
}
.arrow {
  margin-left: auto;
  flex: none;
  transition: transform 0.16s;
}
.destination:hover,
.destination:focus-visible {
  border-color: #bea27f;
}
@media (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (min-width: 761px) {
  .destination:hover {
    transform: translateY(-3px);
    box-shadow: 0 14px 28px -18px #54402849;
  }
  .destination:hover .arrow {
    transform: translateX(5px);
  }
  .destination img {
    transition: transform 0.24s ease-out;
  }
  .destination:hover img {
    transform: rotate(-3deg) scale(1.035);
  }
}
.join {
  padding: clamp(20px, 3vw, 36px);
  margin-bottom: 40px;
  border-left: 5px solid var(--color-primary);
}
.pitch {
  z-index: 1;
  min-width: 0;
}
@media (max-width: 1023px) {
  .lead {
    grid-template-columns: 1.05fr 1fr;
    gap: 0;
  }

  .pitch p {
    font-size: 15px;
  }
  .destinations {
    gap: 16px;
  }
  .destination {
    padding: 24px 16px;
    gap: 12px;
  }
  .destination p {
    font-size: 14px;
  }
  .arrow {
    width: 20px;
  }
}
@media (max-width: 639px) {
  .lead {
    display: flex;
    flex-direction: column;
    padding: 34px 0 20px;
    gap: 18px;
  }
  .pitch {
    max-width: 396px;
    text-align: center;
  }
  .pitch p {
    margin: 0 auto 20px;
    font-size: 15px;
    line-height: 1.8;
    max-width: 322px;
  }
  .pitch h1 {
    margin: 10px 0 12px;
    font-size: clamp(40px, 12vw, 56px);
  }
  .hello {
    justify-content: center;
    font-size: 17px;
  }
  .terminal {
    width: min(74%, 270px);
  }
  .destinations {
    grid-template-columns: 1fr;
    gap: 14px;
    padding-block: 24px;
  }
  .destination {
    padding: 16px;
    gap: 14px;
  }
  .destination img {
    width: 24%;
    max-width: 100px;
  }
  .destination p {
    margin-top: 4px;
  }
  .destination h2 {
    font-size: 20px;
  }
}
</style>
