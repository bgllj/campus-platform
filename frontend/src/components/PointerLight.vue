<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

const layer = ref<HTMLDivElement>()
let media: MediaQueryList | undefined
let active: HTMLElement | null = null
let frame = 0
let x = 0,
  y = 0
let lastX = 0,
  lastY = 0,
  slot = 0

function clear() {
  cancelAnimationFrame(frame)
  frame = 0
  if (active) {
    active.removeAttribute('data-lit')
    // Fade at the last position instead of flashing at the centre on exit.
    active.style.removeProperty('--offset-x')
    active.style.removeProperty('--offset-y')
    active = null
  }
  for (const animation of layer.value?.getAnimations({ subtree: true }) ?? []) animation.cancel()
}

// Reuse a small set of pixels. No timer runs after the last pointer event.
function trace() {
  const pixel = layer.value?.children[slot]
  if (!pixel || Math.hypot(x - lastX, y - lastY) < 18) return
  slot = (slot + 1) % 6
  lastX = x
  lastY = y
  for (const animation of pixel.getAnimations()) animation.cancel()
  const position = `translate(${Math.round(x / 6) * 6 - 2}px,${Math.round(y / 6) * 6 - 2}px)`
  pixel.animate(
    [
      { transform: position, opacity: 0.75 },
      { transform: position + ' translateY(-9px) scale(.3)', opacity: 0 },
    ],
    { duration: 290, easing: 'ease-out' },
  )
}

function paint() {
  frame = 0
  if (!active?.isConnected) return clear()
  const rect = active.getBoundingClientRect()
  const u = x - rect.left,
    v = y - rect.top
  active.style.setProperty('--light-x', u + 'px')
  active.style.setProperty('--light-y', v + 'px')
  if (active.dataset.light === 'scene') {
    active.style.setProperty('--offset-x', Math.round((u / rect.width - 0.5) * 22) + 'px')
    active.style.setProperty('--offset-y', Math.round((v / rect.height - 0.5) * 14) + 'px')
    trace()
  }
  if (!active.hasAttribute('data-lit')) active.dataset.lit = ''
}
function move(e: PointerEvent) {
  if (!media?.matches) return
  if (e.pointerType !== 'mouse' || e.buttons !== 0 || !(e.target instanceof Element)) return clear()
  const target = e.target.closest<HTMLElement>('[data-light]')
  if (target !== active) {
    clear()
    active = target
    lastX = e.clientX
    lastY = e.clientY
  }
  if (!active) return
  x = e.clientX
  y = e.clientY
  if (!frame) frame = requestAnimationFrame(paint)
}
function scroll() {
  if (!active) return
  if (!active.contains(document.elementFromPoint(x, y))) return clear()
  if (!frame) frame = requestAnimationFrame(paint)
}
const listeners = new AbortController()
const route = useRoute()
watch(() => route.path, clear)
onMounted(() => {
  media = window.matchMedia(
    '(min-width: 761px) and (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (forced-colors: none)',
  )
  const options = { passive: true, signal: listeners.signal }
  media.addEventListener(
    'change',
    () => {
      if (!media?.matches) clear()
    },
    options,
  )
  window.addEventListener('pointermove', move, options)
  window.addEventListener('scroll', scroll, options)
  window.addEventListener('pointercancel', clear, options)
  window.addEventListener('blur', clear, options)
  window.addEventListener('resize', clear, options)
  document.addEventListener('visibilitychange', clear, options)
  document.documentElement.addEventListener('pointerleave', clear, options)
})
onUnmounted(() => {
  listeners.abort()
  clear()
})
</script>
<template>
  <div ref="layer" class="traces" aria-hidden="true">
    <i v-for="i in 6" :key="i"></i>
  </div>
</template>
<style scoped>
.traces {
  position: fixed;
  inset: 0;
  z-index: 30;
  overflow: hidden;
  pointer-events: none;
}
.traces i {
  position: absolute;
  inset: 0 auto auto 0;
  width: 5px;
  height: 5px;
  background: #ef6423;
  opacity: 0;
}
.traces i:nth-child(3n) {
  background: #42765e;
  width: 4px;
  height: 4px;
}
</style>
