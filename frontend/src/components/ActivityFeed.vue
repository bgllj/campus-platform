<script setup lang="ts">
import { Clock3, MapPin, ArrowRight, CalendarDays } from '@lucide/vue'
import { useResource, labels, beijing, displayDate, type Feed } from '@/lib/club'
import StatePanel from '@/components/ui/StatePanel.vue'
defineProps<{ channel?: string }>()
const { data, error, load } = useResource<Feed>('/api/v1/activities', (v) => v.items)
</script>
<template>
  <section class="wrap activities" aria-labelledby="events-title">
    <div class="mb-5 flex flex-wrap items-center justify-between gap-2">
      <h2 id="events-title" class="flex items-center gap-3">
        <span class="accent" aria-hidden="true">//</span
        >{{ data?.retrospective && data.items.length ? '往期回顾' : '近期活动' }}
      </h2>
      <span v-if="data?.items.length" class="text-sm text-muted">北京时间</span>
    </div>
    <StatePanel
      v-if="error"
      class="sheet"
      kind="error"
      title="活动暂时加载失败"
      :description="error"
      :retry="load"
    />
    <div v-else-if="!data" class="sheet p-6 text-muted" role="status">正在加载活动…</div>
    <div v-else-if="!data.items.length" class="sheet flex wrap-anywhere items-center gap-5 p-6">
      <CalendarDays aria-hidden="true" class="size-9 shrink-0 text-action" />
      <div>
        <p class="text-lg font-bold">近期活动筹备中</p>
        <p class="mt-1 text-muted">{{ channel || '活动安排将在这里公布。' }}</p>
      </div>
    </div>
    <div v-else class="sheet event-list divide-y divide-line">
      <article
        v-for="{ activity: a, id, state } in data.items"
        :key="id"
        class="event-row"
        data-light="card"
      >
        <div class="calendar" aria-hidden="true">
          <span>{{ Number(beijing(a.starts_at).slice(5, 7)) }} 月</span
          ><strong>{{ beijing(a.starts_at).slice(8, 10) }}</strong>
        </div>
        <div class="min-w-0 wrap-anywhere">
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h3 class="text-xl md:text-2xl">{{ a.title }}</h3>
            <span class="badge" :data-open="state === 'open' && !data.retrospective">{{
              data.retrospective ? '已结束' : labels[state]
            }}</span>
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
            class="inline-flex min-h-11 items-center text-sm font-semibold text-action hover:underline"
            >找备赛伙伴</RouterLink
          >
        </div>
      </article>
    </div>
  </section>
</template>
<style scoped>
.activities {
  margin-top: clamp(28px, 3.2vw, 48px);
}
.accent {
  font: 800 22px var(--font-mono);
  color: var(--color-action);
  letter-spacing: -3px;
}
.event-row {
  display: grid;
  grid-template-columns: 86px minmax(0, 1fr) auto;
  align-items: center;
  gap: 28px;
  padding: 28px 32px;
}
.event-list {
  overflow: clip;
}
.calendar {
  background: #fffcf2;
  text-align: center;
  border: 2px solid var(--color-ink);
  border-radius: 10px;
  overflow: hidden;
  box-shadow: 3px 3px var(--color-ink);
}
.calendar span {
  display: block;
  background: var(--color-primary);
  border-bottom: 2px solid var(--color-ink);
  font-weight: 700;
  font-size: 14px;
  line-height: 27px;
}
.calendar strong {
  font: 800 35px/1.5 var(--font-mono);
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
  flex-direction: column;
  gap: 2px;
}
.event-link {
  justify-content: center;
  min-height: 44px;
  padding: 8px 18px;
  background: var(--color-ink);
  color: white;
  font-weight: 600;
  font-size: 15px;
  border-radius: 8px;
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
  background: #3d5045;
}
@media (max-width: 800px) {
  .event-row {
    padding: 20px;
    gap: 20px;
    grid-template-columns: 66px minmax(0, 1fr);
  }
  .actions {
    grid-column: 2;
    flex-direction: row;
    flex-wrap: wrap;
    gap: 12px;
  }
  .calendar {
    align-self: start;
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
</style>
