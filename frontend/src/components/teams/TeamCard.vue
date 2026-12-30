<script setup lang="ts">
import { ArrowUpRight, Clock3, CarFront } from '@lucide/vue'
import { beijing } from '@/lib/club'
import { states, reviews, type Team } from '@/lib/teams'
defineProps<{ team: Team; mine?: boolean; preview?: boolean }>()
</script>
<template>
  <RouterLink
    :to="'/teams/' + team.id"
    :class="{ 'ride-card': team.ride }"
    class="sheet grid min-w-0 gap-4 p-5 wrap-anywhere transition-colors hover:border-primary sm:p-6"
    data-light="card"
  >
    <div class="flex items-center justify-between gap-2 text-sm">
      <span class="font-semibold text-action"
        ><span v-if="team.ride" class="inline-flex items-center gap-2"
          ><CarFront class="size-5" aria-hidden="true" />{{ team.skills }}</span
        ><template v-else>{{ team.module_name }}</template></span
      >
      <span class="badge" :data-open="team.module_enabled && team.state === 'open'">{{
        !team.module_enabled
          ? '分类已停用'
          : team.state === 'open'
            ? team.ride
              ? '余 ' + team.vacancies + ' 座'
              : '还缺 ' + team.vacancies + ' 人'
            : team.ride && team.expired
              ? '已出发'
              : states[team.state]
      }}</span>
    </div>
    <template v-if="team.ride">
      <div>
        <div class="mb-1 flex items-baseline gap-2 font-semibold tabular-nums">
          <time class="text-3xl tracking-tight" :datetime="team.deadline">{{
            beijing(team.deadline).slice(11)
          }}</time>
          <span class="text-sm text-muted">{{ beijing(team.deadline).slice(0, 10) }} 出发</span>
        </div>
        <component :is="preview ? 'h3' : 'h2'" class="text-xl">{{ team.title }}</component>
        <p class="mt-2 line-clamp-2 text-sm text-muted">{{ team.tasks }}</p>
      </div>
    </template>
    <template v-else>
      <div>
        <component :is="preview ? 'h3' : 'h2'" class="text-xl">{{ team.title }}</component>
        <p class="mt-2 line-clamp-2 text-sm text-muted">{{ team.skills }}</p>
      </div>
      <div class="flex items-center gap-2 text-sm">
        <Clock3 aria-hidden="true" class="size-4 shrink-0" />{{ team.schedule }}
      </div>
    </template>
    <p v-if="mine" class="text-sm text-action">
      队长 · {{ team.captain }} · {{ reviews[team.review] }}
    </p>
    <div
      class="mt-auto flex items-center justify-between border-t border-line pt-3 text-sm text-muted"
    >
      <span v-if="team.ride" class="text-action font-semibold">{{ team.schedule }}</span><span
        v-else
        >{{ beijing(team.deadline) }} 截止</span
      ><ArrowUpRight class="size-5" aria-hidden="true" />
    </div>
  </RouterLink>
</template>
<style scoped>
@media (max-width: 639px) {
  .ride-card {
    gap: 8px;
    padding: 14px 16px;
  }
}
</style>
