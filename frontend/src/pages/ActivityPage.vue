<script setup lang="ts">
import SwipeDeck from '@/components/SwipeDeck.vue'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft, ArrowUpRight, Clock3, MapPin, UsersRound, ClipboardList } from '@lucide/vue'
import { useAccount } from '@/lib/account'
import { displayDate, labels, safeLink, useResource, type Published } from '@/lib/club'
import StatePanel from '@/components/ui/StatePanel.vue'
import { Button } from '@/components/ui/button'
import ShareLink from '@/components/ShareLink.vue'
import SignupForm from '@/components/SignupForm.vue'
const route = useRoute()
const account = useAccount()
const { data, error, load } = useResource<Published>(
  `/api/v1/activities/${route.params.id}`,
  (v) => [v],
)
const a = computed(() => data.value?.activity)
const externalHost = computed(() => {
  const link = safeLink(a.value?.signup_url ?? '')
  return link ? new URL(link).hostname : ''
})
</script>
<template>
  <div class="mobile-detail wrap max-w-3xl pb-12 pt-6">
    <RouterLink
      to="/"
      class="mb-4 inline-flex min-h-11 items-center gap-2 font-semibold text-muted hover:text-action"
      ><ArrowLeft class="size-4" aria-hidden="true" />返回首页</RouterLink
    >
    <StatePanel
      v-if="error"
      class="sheet"
      kind="error"
      title="无法查看活动"
      :description="error"
      :retry="load"
    />
    <StatePanel v-else-if="!data || !a" class="sheet" kind="loading" title="正在加载活动…" />
    <div v-else class="grid min-w-0 gap-5">
      <SwipeDeck label="活动信息" :initial="route.hash === '#signup' ? 1 : 0">
        <article data-slide="活动详情" class="sheet min-w-0 overflow-hidden wrap-anywhere">
          <header data-light="card" class="activity-cover editor-box border-b border-line">
            <div class="mb-3 flex flex-wrap items-center gap-3">
              <span class="font-mono text-sm font-bold text-action">// 协会活动</span>
              <span class="badge" :data-open="data.state === 'open'">{{ labels[data.state] }}</span>
            </div>
            <h1>{{ a.title }}</h1>
            <ul class="mt-5 grid gap-2 text-[15px]">
              <li>
                <Clock3 aria-hidden="true" />{{ displayDate(a.starts_at, a.ends_at) }}（北京时间）
              </li>
              <li><MapPin aria-hidden="true" />{{ a.place }}</li>
              <li><UsersRound aria-hidden="true" />参加条件 · {{ a.eligibility }}</li>
            </ul>
          </header>
          <div class="editor-box">
            <p class="whitespace-pre-line leading-7">{{ a.description }}</p>
            <template v-if="a.recap"
              ><h2 class="mb-2 mt-6">活动回顾</h2>
              <p class="whitespace-pre-line">{{ a.recap }}</p></template
            >
            <div class="share-actions mt-4 flex flex-wrap gap-1 sm:mt-5 sm:gap-3">
              <ShareLink :id="data.id" :form="a.mode === 'form'" />
              <Button v-if="a.team_keyword" variant="ghost" as-child
                ><RouterLink :to="{ path: '/teams', query: { q: a.team_keyword } }"
                  >找备赛伙伴<ArrowUpRight aria-hidden="true" /></RouterLink
              ></Button>
            </div>
          </div>
        </article>
        <section
          v-if="a.signup_start && a.signup_end"
          :data-slide="a.mode === 'form' ? '报名表' : '外部报名'"
          class="sheet editor-box"
        >
          <h1 class="mb-2 break-words sm:hidden">{{ a.title }}</h1>
          <h2 class="flex items-center gap-3">
            <ClipboardList aria-hidden="true" class="text-action" />{{
              a.mode === 'form' ? '活动报名表' : '外部报名'
            }}
          </h2>
          <p class="mb-3 mt-1 text-sm text-muted sm:mb-5 sm:mt-2">
            报名时间 · {{ displayDate(a.signup_start, a.signup_end) }}（北京时间）
          </p>
          <p v-if="data.state !== 'open'" class="font-semibold">{{ labels[data.state] }}</p>
          <template v-if="a.mode === 'external'">
            <template v-if="data.state === 'open' && safeLink(a.signup_url)">
              <p class="mb-3 text-sm text-muted">
                报名资料由 {{ externalHost }} 收集和管理，请核对网址后填写。
              </p>
              <Button as-child
                ><a :href="safeLink(a.signup_url)" rel="noopener noreferrer" target="_blank"
                  >前往外部报名<ArrowUpRight aria-hidden="true" /></a
              ></Button>
            </template>
          </template>
          <SignupForm
            v-else-if="account.profile"
            :key="account.profile.id + '-' + a.version"
            :event="data"
            @refresh="load"
          />
          <template v-else-if="data.state === 'open'">
            <p v-if="account.state === 'pending' || account.state === 'unknown'" role="status">
              正在确认登录状态…
            </p>
            <div v-else>
              <p class="mb-4">
                {{
                  account.errorMessage ||
                  '登录后即可填写，共 ' + a.questions.length + ' 题，每个账号限提交一次。'
                }}
              </p>
              <Button as-child
                ><RouterLink :to="{ path: '/login', query: { next: route.path + '#signup' } }"
                  >登录后填写</RouterLink
                ></Button
              >
            </div>
          </template>
        </section>
      </SwipeDeck>
    </div>
  </div>
</template>
<style scoped>
li {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
li svg {
  width: 18px;
  flex-shrink: 0;
}
@media (max-width: 639px) {
  .share-actions :deep([data-slot='button']) {
    padding-inline: 10px;
    font-size: 14px;
  }
  section h1 {
    font-size: 18px;
  }
  section h2 {
    font-size: 15px;
    color: var(--color-action);
    gap: 6px;
  }
  section h2 svg {
    width: 18px;
    height: 18px;
  }
}
</style>
