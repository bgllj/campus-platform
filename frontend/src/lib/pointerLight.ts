import { onMounted, onUnmounted, watch } from 'vue'
import { useRoute } from 'vue-router'

export function usePointerLight() {
  let media: MediaQueryList | undefined
  let active: HTMLElement | null = null
  let frame = 0
  let x = 0,
    y = 0

  function clear() {
    cancelAnimationFrame(frame)
    frame = 0
    if (active) {
      active.removeAttribute('data-lit')
      // 只重置曲线的位置，让柔光在指针离开的地方淡出。
      active.style.removeProperty('--offset-x')
      active.style.removeProperty('--offset-y')
      active.style.removeProperty('--tilt')
      active = null
    }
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
      active.style.setProperty('--tilt', ((u / rect.width - 0.5) * 5).toFixed(2) + 'deg')
    }
    if (!active.hasAttribute('data-lit')) active.dataset.lit = ''
  }
  function move(e: PointerEvent) {
    if (!media?.matches) return
    if (e.pointerType !== 'mouse' || e.buttons !== 0 || !(e.target instanceof Element))
      return clear()
    const target = e.target.closest<HTMLElement>('[data-light]')
    if (target !== active) {
      clear()
      active = target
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
}
