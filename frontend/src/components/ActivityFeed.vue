<script setup lang="ts">
import { Clock3, MapPin, ArrowRight } from '@lucide/vue'
import { useResource, labels, beijing, displayDate, type Feed } from '@/lib/club'
import ClubIcon from './ClubIcon.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
defineProps<{ channel?: string }>()
const { data, error, load } = useResource<Feed>('/api/v1/activities', (v) => v.items)
</script>
<template>
  <section id="activities" tabindex="-1" class="activities" aria-labelledby="events-title">
    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
      <h2 id="events-title" class="section-title">
        {{ data?.retrospective && data.items.length ? '往期回顾' : '近期活动' }}
      </h2>
      <span v-if="data?.items.length" class="text-sm text-muted">北京时间</span>
    </div>
    <StatePanel
      data-slide="近期活动"
      v-if="error"
      class="sheet"
      kind="error"
      title="活动暂时加载失败"
      :description="error"
      :retry="load"
    />
    <div data-slide="近期活动" v-else-if="!data" class="sheet p-6 text-muted" role="status">
      正在加载活动…
    </div>
    <div
      data-slide="近期活动"
      v-else-if="!data.items.length"
      class="sheet flex wrap-anywhere items-center gap-5 p-6"
    >
      <ClubIcon name="calendar" class="size-9 shrink-0 text-action" />
      <div>
        <p class="text-lg font-bold">近期活动筹备中</p>
        <p class="mt-1 text-muted">{{ channel || '活动安排将在这里公布。' }}</p>
      </div>
    </div>
    <div v-else class="sheet event-list divide-y divide-line">
      <article
        v-for="{ activity: a, id, state } in data.items"
        :key="id"
        :data-slide="data.retrospective ? '往期回顾' : '近期活动'"
        class="event-row"
        data-light="card"
      >
        <div class="calendar" aria-hidden="true">
          <strong>{{ beijing(a.starts_at).slice(8, 10) }}</strong>
          <span>{{ Number(beijing(a.starts_at).slice(5, 7)) }} 月</span>
        </div>
        <div class="min-w-0 wrap-anywhere">
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h3 class="text-xl md:text-[21px]">{{ a.title }}</h3>
            <span class="badge" :data-open="state === 'open' && !data.retrospective">{{
              data.retrospective ? '已结束' : labels[state]
            }}</span>
            <span class="mobile-time">北京时间</span>
          </div>
          <div class="details">
            <span><Clock3 aria-hidden="true" />{{ displayDate(a.starts_at, a.ends_at) }}</span>
            <span><MapPin aria-hidden="true" />{{ a.place }}</span>
          </div>
          <p v-if="data.retrospective" class="mt-2 line-clamp-2 text-muted">{{ a.recap }}</p>
          <template v-else>
            <p class="mt-2 text-sm text-muted">参加条件 · {{ a.eligibility }}</p>
            <p v-if="a.signup_start && a.signup_end" class="mt-1 text-sm text-muted">
              报名时间 · {{ displayDate(a.signup_start, a.signup_end) }}
            </p>
          </template>
        </div>

        <div class="actions">
          <RouterLink :to="'/activities/' + id" class="event-link"
            >{{ data.retrospective ? '查看回顾' : state === 'open' ? '查看并报名' : '查看详情'
            }}<ArrowRight aria-hidden="true" class="size-4"
          /></RouterLink>
          <RouterLink
            v-if="a.team_keyword && !data.retrospective"
            :to="{ path: '/teams', query: { q: a.team_keyword } }"
            class="inline-flex min-h-11 items-center text-sm font-medium text-muted hover:underline"
            >找备赛伙伴</RouterLink
          >
        </div>
      </article>
    </div>
  </section>
</template>
<style scoped>
.activities {
  min-width: 0;
  scroll-margin-block: 28px;
}
.event-row {
  display: grid;
  grid-template-columns: 78px minmax(0, 1fr);
  align-content: center;
  gap: 16px 24px;
  padding: 23px 28px;
}
.event-list {
  overflow: clip;
}
.calendar {
  align-self: start;
  display: grid;
  justify-items: center;
  padding-right: 18px;
  border-right: 1px solid var(--color-line);
  font-variant-numeric: tabular-nums;
}
.calendar span {
  font-size: 14px;
  color: var(--color-muted);
  margin-top: 6px;
}
.calendar strong {
  font-size: 42px;
  font-weight: 550;
  color: var(--color-primary);
  letter-spacing: -0.05em;
  line-height: 1.12;
}
.details {
  display: flex;
  flex-wrap: wrap;
  column-gap: 20px;
  row-gap: 4px;
  margin-top: 12px;
  font-size: 15px;
}
.details span,
.event-link,
.actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.details svg {
  width: 17px;
  flex: none;
}
.actions {
  grid-column: 2;
  flex-wrap: wrap;
  gap: 20px;
}
.event-link {
  justify-content: center;
  min-height: 44px;
  padding: 8px 18px;
  background: var(--color-ink);
  color: white;
  font-weight: 550;
  font-size: 15px;
  border-radius: 24px;
}
.event-link svg {
  transition: transform 0.2s;
}
@media (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (min-width: 761px) {
  .event-link:hover svg {
    transform: translateX(3px);
  }
}
.event-link:hover {
  background: #32394b;
}
@media (min-width: 1024px) {
  .activities > .sheet {
    min-height: 230px;
  }
  .event-row {
    min-height: 228px;
  }
}
@media (max-width: 800px) {
  .event-row {
    padding: 20px;
    gap: 20px;
    grid-template-columns: 66px minmax(0, 1fr);
  }
  .actions {
    gap: 12px;
  }
}
@media (max-width: 560px) {
  .event-row {
    display: block;
  }
  .calendar {
    display: none;
  }
  .actions {
    margin-top: 16px;
  }
  .details {
    font-size: 14px;
  }
  .event-link {
    padding-inline: 13px;
  }
}

.mobile-time {
  display: none;
}
@media (max-width: 639px) {
  .activities,
  .event-list {
    display: contents;
  }
  .activities > div:first-child {
    display: none;
  }
  .event-row {
    position: relative;
    display: block;
    background: white;
    border: 1px solid var(--color-line);
    border-radius: 16px;
    padding: 16px;
  }
  .calendar {
    display: none;
  }
  .event-row h3 {
    font-size: 18px;
    line-height: 1.4;
  }
  .details {
    font-size: 14px;
    row-gap: 3px;
    margin-top: 9px;
    column-gap: 14px;
  }
  .details span {
    min-width: 0;
  }
  .details svg {
    width: 15px;
    height: 16px;
  }
  .event-row p {
    font-size: 13px;
    line-height: 1.55;
  }
  .actions {
    gap: 16px;
    margin-top: 12px;
  }
  .event-link {
    font-size: 14px;
    padding: 8px 14px;
  }
  .mobile-time {
    display: block;
    font-size: 12px;
    color: var(--color-muted);
    margin-left: auto;
  }
}
@media (max-width: 639px) and (max-height: 720px) {
  .event-row {
    padding: 12px 14px;
  }
  .details,
  .actions {
    margin-top: 6px;
  }
}
</style>
