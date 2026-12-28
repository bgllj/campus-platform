<script setup lang="ts">
import { ArrowUpRight, Clock3 } from '@lucide/vue'
import { beijing } from '@/lib/club'
import { categories, states, reviews, type Team } from '@/lib/teams'
defineProps<{ team: Team; mine?: boolean; preview?: boolean }>()
</script>
<template>
  <RouterLink
    :to="'/teams/' + team.id"
    class="sheet grid min-w-0 gap-4 p-5 wrap-anywhere transition-colors hover:border-primary sm:p-6"
    data-light="card"
  >
    <div class="flex items-center justify-between gap-2 text-sm">
      <span class="font-semibold text-action">{{ categories[team.category] }}</span>
      <span class="badge" :data-open="team.state === 'open'">{{
        team.state === 'open' ? '还缺 ' + team.vacancies + ' 人' : states[team.state]
      }}</span>
    </div>
    <div>
      <component :is="preview ? 'h3' : 'h2'" class="text-xl">{{ team.title }}</component>
      <p class="mt-2 line-clamp-2 text-sm text-muted">{{ team.skills }}</p>
    </div>
    <div class="flex items-center gap-2 text-sm">
      <Clock3 aria-hidden="true" class="size-4 shrink-0" />{{ team.schedule }}
    </div>
    <p v-if="mine" class="text-sm text-action">
      队长 · {{ team.captain }} · {{ reviews[team.review] }}
    </p>
    <div
      class="mt-auto flex items-center justify-between border-t border-line pt-3 text-sm text-muted"
    >
      <span>{{ beijing(team.deadline) }} 截止</span
      ><ArrowUpRight class="size-5" aria-hidden="true" />
    </div>
  </RouterLink>
</template>
