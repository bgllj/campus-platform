<script setup lang="ts">
import SwipeDeck from '@/components/SwipeDeck.vue'
import { ref } from 'vue'
import { ArrowRight, ArrowUpRight, ArrowDown } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { directories } from '@/lib/sections'
import SignalBackdrop from '@/components/SignalBackdrop.vue'
import FlowArt from '@/components/FlowArt.vue'
import { useResource, safeLink, type Club } from '@/lib/club'
import ActivityFeed from '@/components/ActivityFeed.vue'
import FeaturedTools from '@/components/tools/FeaturedTools.vue'
import LatestTeams from '@/components/teams/LatestTeams.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
const deck = ref<InstanceType<typeof SwipeDeck>>()
function browse(e: MouseEvent) {
  if (!window.matchMedia('(max-width:639px)').matches) return
  e.preventDefault()
  deck.value?.show(0, true)
  const el = document.querySelector<HTMLElement>('#activities [data-slide]')
  if (el) {
    el.tabIndex = -1
    el.focus({ preventScroll: true })
  }
}
const info = ref<HTMLElement>()
const { data: club, error, load } = useResource<Club>('/api/v1/club')
function join() {
  if (info.value) deck.value?.show(info.value, true)
  info.value?.focus({ preventScroll: true })
  info.value?.scrollIntoView({ block: 'center' })
}
</script>
<template>
  <section class="intro" data-light="scene" aria-labelledby="club">
    <SignalBackdrop />
    <div class="wrap lead">
      <div class="pitch">
        <div class="hello" lang="en"><span aria-hidden="true"></span>Hello, World!</div>
        <h1 id="club">计算机协会<span aria-hidden="true"></span></h1>
        <p class="wrap-anywhere whitespace-pre-line">
          {{ club?.directions || '编程学习 · 项目开发 · 组队参赛' }}<br />{{
            club?.intro || (error ? '协会资料暂时无法加载。' : '正在加载协会资料…')
          }}
        </p>
        <div class="shortcuts">
          <Button size="lg" @click="join">加入协会<ArrowUpRight aria-hidden="true" /></Button>
          <a class="browse" @click="browse" href="#activities"
            >浏览活动<ArrowDown aria-hidden="true"
          /></a>
        </div>
      </div>
      <FlowArt class="art" />
    </div>
  </section>
  <SwipeDeck ref="deck" label="协会动态" class="home-deck">
    <div class="wrap overview">
      <ActivityFeed :channel="club?.channel" />
      <section class="explore" aria-labelledby="explore-title">
        <h2 class="section-title mb-4" id="explore-title">探索入口</h2>
        <div class="destinations">
          <RouterLink
            v-for="item in directories"
            :key="item.to"
            :to="item.to"
            class="sheet destination"
            data-light="card"
          >
            <img :src="item.art" alt="" width="56" height="56" />
            <div>
              <h3>{{ item.title }}</h3>
              <p>{{ item.description }}</p>
            </div>
            <ArrowRight class="arrow" aria-hidden="true" />
          </RouterLink>
        </div>
      </section>
    </div>
    <LatestTeams />
    <FeaturedTools />
    <section
      id="join"
      data-slide="入会指南"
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
  </SwipeDeck>
</template>
<style scoped>
.intro {
  position: relative;
  overflow: clip;
  isolation: isolate;
  border-bottom: 1px solid var(--color-line);
}
.lead {
  display: grid;
  align-items: center;
  grid-template-columns: 1fr 1.06fr;
  gap: 24px;
  padding-block: clamp(32px, 2.9vw, 44px);
}
.hello {
  display: flex;
  align-items: center;
  gap: 12px;
  color: var(--color-action);
  font: 550 clamp(15px, 1.2vw, 17px)/1.4 var(--font-mono);
  letter-spacing: 0.015em;
}
.hello span {
  background: var(--color-primary);
  width: 28px;
  height: 2px;
}
.pitch h1 {
  font-size: clamp(48px, 5.5vw, 80px);
  line-height: 1.23;
  margin: 16px 0 20px;
  font-weight: 720;
  letter-spacing: -0.055em;
}
.pitch h1 span {
  display: inline-block;
  width: 0.135em;
  height: 0.135em;
  margin-left: 0.1em;
  background: var(--color-primary);
  border-radius: 50%;
}
.pitch p {
  color: var(--color-muted);
  line-height: 1.9;
  font-size: clamp(16px, 1.28vw, 18px);
  margin-bottom: 32px;
  text-wrap: pretty;
}
.shortcuts,
.browse {
  display: flex;
  align-items: center;
}
.shortcuts {
  flex-wrap: wrap;
  gap: 30px;
}
.pitch button {
  border-radius: 32px;
  font-size: 16px;
  gap: 16px;
  box-shadow: 0 5px 14px -6px #244ef04f;
}
.browse {
  gap: 10px;
  min-height: 48px;
  color: var(--color-ink);
  font-weight: 550;
}
.browse svg {
  width: 17px;
  height: 17px;
}
.browse:hover {
  color: var(--color-action);
}
.browse svg,
.pitch button svg {
  transition: transform 0.2s ease;
}
@media (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) {
  .browse:hover svg {
    transform: translateY(2px);
  }
  .pitch button:hover svg {
    transform: translate(2px, -2px);
  }
}
.art {
  width: 100%;
  height: auto;
  max-width: 546px;
  justify-self: center;
}
.overview {
  display: grid;
  grid-template-columns: minmax(0, 1.68fr) minmax(344px, 1fr);
  gap: clamp(28px, 3.3vw, 48px);
  align-items: start;
  padding-block: clamp(30px, 2.65vw, 40px);
}
.destinations {
  display: grid;
  gap: 14px;
}
.destination {
  display: flex;
  gap: 16px;
  align-items: center;
  padding: 18px 24px;
  min-height: 108px;
  transition:
    transform 0.2s,
    box-shadow 0.2s,
    border-color 0.2s;
}
.destination img {
  width: 46px;
  height: auto;
  flex: none;
}
.destination h3 {
  font-size: 18px;
}
.destination p {
  font-size: 14px;
  color: var(--color-muted);
  margin-top: 4px;
}
.arrow {
  width: 21px;
  color: var(--color-muted);
  margin-left: auto;
  flex: none;
  transition: transform 0.16s;
}
.destination:hover,
.destination:focus-visible {
  border-color: #b4c5fc;
}
@media (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (min-width: 761px) {
  .destination:hover {
    transform: translateY(-3px);
    box-shadow: 0 12px 30px -18px #22325f33;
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
  background: var(--color-paper);
  border: none;
  box-shadow: none;
}
.pitch {
  z-index: 1;
  min-width: 0;
}
@media (min-width: 1024px) and (max-height: 850px) {
  .lead {
    padding-block: clamp(20px, 7vh - 28px, 32px);
  }
  .art {
    max-width: clamp(416px, 110vh - 380px, 546px);
  }
  .pitch h1 {
    font-size: clamp(48px, min(5.65vw, 9.2vh), 82px);
  }
  .pitch p {
    margin-bottom: 22px;
  }
  .overview {
    padding-block: 24px;
  }
}
@media (max-width: 1023px) {
  .overview {
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }
  .shortcuts {
    gap: 24px;
  }
  .pitch button {
    min-height: 48px;
    gap: 10px;
    padding-inline: 16px;
    font-size: 16px;
  }
  .lead {
    grid-template-columns: 1.05fr 1fr;
    gap: 0;
  }

  .pitch p {
    font-size: 15px;
  }
  .destinations {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .destination {
    padding: 14px;
    gap: 10px;
  }
  .arrow {
    width: 20px;
  }
}

@media (max-width: 639px) {
  .lead {
    display: block;
    position: relative;
    padding-block: clamp(16px, 3.6svh, 36px) clamp(16px, 3svh, 28px);
  }
  .pitch {
    position: relative;
  }
  .hello {
    font-size: 13px;
    gap: 8px;
  }
  .hello span {
    width: 20px;
  }
  .pitch h1 {
    font-size: clamp(30px, 8.8vw, 46px);
    margin: 9px 0 13px;
    line-height: 1.23;
  }
  .pitch p {
    font-size: 14px;
    line-height: 1.65;
    margin-bottom: 16px;
    color: #47516b;
  }
  .art {
    position: absolute;
    right: -1%;
    top: clamp(8px, 2.5svh, 24px);
    width: min(40%, 162px);
  }
  .shortcuts {
    gap: 22px;
  }
  .pitch button {
    font-size: 15px;
    min-height: 44px;
    padding: 8px 17px;
  }
  .browse {
    font-size: 14px;
    gap: 6px;
    min-height: 44px;
  }
  .browse svg {
    width: 16px;
  }
  .overview {
    display: contents;
  }
  .explore {
    display: none;
  }
  .home-deck {
    width: calc(100% - 32px);
    margin: clamp(8px, 2svh, 20px) auto 0;
  }
  .home-deck .join {
    padding: 18px;
  }
  .home-deck .join h2 {
    font-size: 19px;
  }
  .join p {
    font-size: 14px;
  }
  .home-deck :deep(.swipe-tabs) {
    justify-content: space-between;
    gap: 4px;
  }
  .home-deck :deep(.swipe-tabs button) {
    flex: none;
    font-size: clamp(14px, 4vw, 16px);
  }
  .home-deck :deep(.swipe-tabs button[aria-pressed='true']::after) {
    width: 100%;
  }
}
@media (max-width: 639px) and (max-height: 720px) {
  .lead {
    padding-block: 14px;
  }
  .pitch h1 {
    margin: 6px 0 8px;
  }
  .pitch p {
    margin-bottom: 9px;
  }
  .art {
    top: 5px;
  }
  .home-deck {
    margin-top: 3px;
  }
  .home-deck :deep(.swipe-tabs) {
    margin-bottom: 9px;
  }
}
</style>
