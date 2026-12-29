<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, useId } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'

const props = defineProps<{ label: string; initial?: number }>()
const id = useId()
const rail = ref<HTMLElement>()
const mobile = ref(false)
const current = ref(0)
const names = ref<string[]>([])
const tabs = computed(() => [...new Set(names.value.filter(Boolean))])
const total = computed(() => names.value.length)
const media = window.matchMedia('(max-width: 639px)')
let cards: HTMLElement[] = []
let width = 0
let pending: number | undefined
let fallback: ReturnType<typeof setTimeout> | undefined

// Only the visible panel determines page height. Keep all forms mounted while switching.
function measure() {
  const track = rail.value,
    active = cards[current.value]
  if (!track || !active || !mobile.value) return
  const height = active.offsetHeight + 'px'
  if (track.style.height !== height) track.style.height = height
  if (track.scrollTop) track.scrollTop = 0
  if (width !== track.clientWidth) {
    width = track.clientWidth
    track.scrollLeft = active.offsetLeft
  }
}
// A question can resize the enclosing activity panel. Batch writes outside observer delivery.
let frame = 0
const sizes = new ResizeObserver(() => {
  if (frame) return
  frame = requestAnimationFrame(() => {
    frame = 0
    measure()
  })
})
function activate(n: number) {
  const active = cards[n]
  if (!active) return
  current.value = n
  cards.forEach((el, i) => {
    el.inert = i !== n
  })
  measure()
}
function stop() {
  clearTimeout(fallback)
  pending = undefined
}
function sync() {
  const track = rail.value
  if (!track || !mobile.value) return
  const next = cards.findIndex(
    (c) => Math.abs(c.offsetLeft - track.scrollLeft) <= track.clientWidth / 2,
  )
  if (next < 0) return
  if (pending !== undefined && next !== pending) return
  if (next !== current.value) activate(next)
  if (Math.abs(cards[next]!.offsetLeft - track.scrollLeft) < 1) stop()
}
function show(target: number | HTMLElement, instant = false) {
  const track = rail.value
  const index = typeof target === 'number' ? target : cards.indexOf(target)
  const active = cards[index]
  if (!mobile.value || !track || !active) return
  stop()
  const smooth = !instant && !window.matchMedia('(prefers-reduced-motion: reduce)').matches
  if (smooth) {
    pending = index
    fallback = setTimeout(() => {
      // Browser focus or scroll anchoring can abort a smooth scroll mid-transition.
      // Finish the explicit navigation unless a new gesture has taken over.
      show(index, true)
    }, 800)
  }
  activate(index)
  track.scrollTo({ left: active.offsetLeft, top: 0, behavior: smooth ? 'smooth' : 'instant' })
  if (!instant && track.getBoundingClientRect().top < 0)
    track.parentElement?.scrollIntoView({ block: 'start' })
}
function keys(e: KeyboardEvent) {
  if (
    e.defaultPrevented ||
    e.altKey ||
    e.metaKey ||
    e.ctrlKey ||
    !(e.target instanceof HTMLElement) ||
    e.target.closest('.swipe-deck') !== rail.value?.parentElement ||
    e.target.closest('input,textarea,select,[contenteditable],dialog')
  )
    return
  const pos = (
    {
      ArrowLeft: current.value - 1,
      ArrowRight: current.value + 1,
      Home: 0,
      End: total.value - 1,
    } as Record<string, number>
  )[e.key]
  if (pos === undefined) return
  e.preventDefault()
  show(pos)
  rail.value?.focus({ preventScroll: true })
}
// A single horizontal track can contain several independent, asynchronously loaded lists.
function collect() {
  if (!rail.value || !mobile.value) return
  const next = Array.from(rail.value.querySelectorAll<HTMLElement>('[data-slide]')).filter(
    (el) => el.closest('.swipe-rail') === rail.value,
  )
  const labels = next.map((el) => el.dataset.slide ?? '')
  if (
    next.length === cards.length &&
    next.every((el, i) => el === cards[i] && labels[i] === names.value[i])
  )
    return
  const previous = cards[current.value]
  const lastName = names.value[current.value]
  let index = previous ? next.indexOf(previous) : (props.initial ?? 0)
  if (index < 0 && lastName) index = labels.indexOf(lastName)
  stop()
  sizes.disconnect()
  cards = next
  names.value = labels
  cards.forEach((el) => sizes.observe(el))
  if (cards.length) show(Math.max(0, Math.min(index, cards.length - 1)), true)
}
const changes = new MutationObserver(collect)
function disconnect() {
  cancelAnimationFrame(frame)
  frame = 0
  changes.disconnect()
  sizes.disconnect()
  stop()
  cards.forEach((el) => (el.inert = false))
  cards = []
  names.value = []
  width = 0
  rail.value?.style.removeProperty('height')
}
function layout() {
  mobile.value = media.matches
  if (!rail.value) return
  if (!media.matches) {
    disconnect()
    return
  }
  changes.observe(rail.value, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['data-slide'],
  })
  collect()
}
onMounted(() => {
  layout()
  media.addEventListener('change', layout)
})
onUnmounted(() => {
  media.removeEventListener('change', layout)
  disconnect()
})
const hasNext = computed(() => mobile.value && current.value < total.value - 1)
defineExpose({ show, hasNext, current })
</script>
<template>
  <div class="swipe-deck">
    <div
      v-if="mobile && tabs.length > 1"
      class="swipe-tabs"
      role="group"
      :aria-label="label + '分区'"
    >
      <button
        v-for="name in tabs"
        :key="name"
        type="button"
        :aria-controls="id"
        :aria-pressed="names[current] === name"
        @click="show(names.indexOf(name))"
      >
        {{ name }}
      </button>
    </div>
    <div
      ref="rail"
      :id="id"
      class="swipe-rail"
      :role="mobile ? 'group' : undefined"
      :aria-label="mobile ? label : undefined"
      :tabindex="mobile && total > 1 ? 0 : undefined"
      @scroll.passive="sync"
      @pointerdown.passive="stop"
      @wheel.passive="stop"
      @keydown="mobile && keys($event)"
    >
      <slot />
    </div>
    <slot
      v-if="mobile && total > 1 && tabs.length !== total"
      name="pagination"
      :current="current"
      :show="show"
    >
      <div class="swipe-position">
        <button
          type="button"
          :disabled="current === 0"
          :aria-controls="id"
          :aria-label="'上一项，' + label"
          @click="show(current - 1)"
        >
          <ChevronLeft aria-hidden="true" />
        </button>
        <div aria-live="polite" aria-atomic="true" class="position-text">
          <span class="sr-only"
            >{{ names[current] || label }}，第 {{ current + 1 }} 项，共 {{ total }} 项</span
          >
          <span v-if="total <= 7" class="swipe-dots" aria-hidden="true"
            ><i v-for="n in total" :key="n" :class="{ selected: n === current + 1 }"
          /></span>
          <span v-else aria-hidden="true">{{ current + 1 }} / {{ total }}</span>
        </div>
        <button
          type="button"
          :disabled="current === total - 1"
          :aria-controls="id"
          :aria-label="'下一项，' + label"
          @click="show(current + 1)"
        >
          <ChevronRight aria-hidden="true" />
        </button>
      </div>
    </slot>
  </div>
</template>
<style scoped>
.swipe-deck,
.swipe-rail {
  display: contents;
}
@media (max-width: 639px) {
  .swipe-deck {
    display: block;
    min-width: 0;
    scroll-margin-top: 8px;
  }
  .swipe-tabs {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    margin: 0 0 14px;
    border-bottom: 1px solid var(--color-line);
  }
  .swipe-tabs button {
    flex: 1;
    min-width: 0;
    min-height: 46px;
    font-weight: 600;
    font-size: 15px;
    position: relative;
    color: var(--color-muted);
  }
  .swipe-tabs button[aria-pressed='true'] {
    color: var(--color-action);
  }
  .swipe-tabs button[aria-pressed='true']::after {
    content: '';
    position: absolute;
    bottom: -1px;
    left: 50%;
    width: 28px;
    height: 3px;
    background: currentColor;
    border-radius: 3px;
    transform: translateX(-50%);
  }
  .swipe-rail {
    position: relative;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 100%;
    align-items: start;
    gap: 12px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
    scroll-snap-type: x mandatory;
    overscroll-behavior-x: contain;
  }
  .swipe-rail::-webkit-scrollbar {
    display: none;
  }
  .swipe-rail:focus-visible {
    outline-offset: 1px;
  }
  .swipe-rail :deep([data-slide]) {
    scroll-snap-align: start;
    scroll-snap-stop: always;
    min-width: 0;
    width: 100%;
    margin: 0;
  }
  .swipe-rail :deep([data-slide]:focus-visible) {
    outline-offset: -3px;
  }
  .swipe-position,
  .swipe-position button,
  .swipe-dots,
  .position-text {
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .swipe-position {
    gap: 8px;
    margin: 5px auto 0;
    color: var(--color-muted);
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }
  .swipe-position button {
    width: 44px;
    height: 44px;
    color: var(--color-action);
  }
  .swipe-position button:disabled {
    color: #adb5c7;
  }
  .swipe-position svg {
    width: 18px;
    height: 18px;
  }
  .swipe-dots {
    gap: 7px;
  }
  .swipe-dots i {
    width: 6px;
    height: 6px;
    border-radius: 8px;
    background: #cbd2e2;
    transition: width 0.2s;
  }
  .swipe-dots .selected {
    background: var(--color-primary);
    width: 20px;
  }
  @media (forced-colors: active) {
    .swipe-dots i {
      border: 1px solid CanvasText;
    }
    .swipe-tabs button[aria-pressed='true'] {
      text-decoration: underline;
    }
  }
}
</style>
