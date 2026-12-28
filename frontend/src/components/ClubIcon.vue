<script setup lang="ts">
defineProps<{
  name: 'home' | 'team' | 'tool' | 'calendar' | 'chat' | 'bell' | 'person'
}>()
</script>
<template>
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.65"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <g v-if="name === 'home'">
      <path
        class="wash"
        d="M3 10.3a3 3 0 0 1 1.2-2.4l6-4.6a3 3 0 0 1 3.6 0l6 4.6a3 3 0 0 1 1.2 2.4V18a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3Z"
      />
      <path d="m8 10 3 3-3 3" />
      <path class="key" d="M13.7 16H16.6" />
    </g>
    <g v-else-if="name === 'team'">
      <circle class="wash" cx="9" cy="7.5" r="4" />
      <path
        class="wash"
        d="M2 19.2C2 15.6 5.5 14 9 14s7 1.6 7 5.2c0 .8-.7 1.3-1.5 1.3h-11C2.7 20.5 2 20 2 19.2Z"
      />
      <path class="key" d="M16 4.2a3.8 3.8 0 0 1 0 7.5" />
      <path d="M18.2 14.5c2.5.7 3.8 2.6 3.8 4.5 0 1-.6 1.5-1.6 1.5h-.9" />
    </g>
    <g v-else-if="name === 'tool'">
      <path class="wash" d="m2 7.5 10-5 10 5-10 5Z" />
      <path d="m2 12 10 5 10-5M2 16.5l10 5 10-5" />
    </g>
    <g v-else-if="name === 'calendar'">
      <rect class="wash" x="3" y="5" width="18" height="16" rx="3.5" />
      <path d="M7.5 3v4m9-4v4M3 10h18" />
      <path class="key" d="M8 15.4h3.3" />
      <path d="M15.7 15.4h.1" />
    </g>
    <g v-else-if="name === 'chat'">
      <path
        class="wash"
        d="M2.5 11.5c0-5 4-8.5 9.5-8.5s9.5 3.5 9.5 8.5S17.5 20 12 20a12 12 0 0 1-4-.6L3.4 21l1-4.3a8 8 0 0 1-1.9-5.2Z"
      />
      <path d="M7.5 11.6h.1m4.3 0h.2" />
      <path class="key" d="M16.4 11.6h.1" />
    </g>
    <g v-else-if="name === 'bell'">
      <path
        class="wash"
        d="M5 10a7 7 0 1 1 14 0c0 4 2 4.3 2 6 0 1-.6 1.6-1.8 1.6H4.8C3.6 17.6 3 17 3 16c0-1.7 2-2 2-6Z"
      />
      <path class="key" d="M10 20.4a2.5 2.5 0 0 0 4 0" />
    </g>
    <g v-else>
      <circle class="wash" cx="12" cy="7.4" r="4.4" />
      <path class="wash" d="M4 19c0-3 3.4-5 8-5s8 2 8 5c0 1.4-1 2-2 2H6c-1 0-2-.6-2-2Z" />
    </g>
  </svg>
</template>
<style scoped>
.wash {
  fill: currentColor;
  fill-opacity: 0.035;
}
.key {
  stroke-width: 2;
}
</style>
