<script lang="ts">
// 每个椭圆依次旋转，总计三个半周。按景深排列，避免悬停时重新计算。
const count = 184
const contours = Array.from({ length: count }, (_, index) => {
  const t = (2 * Math.PI * index) / count
  const x = 159 * Math.cos(t)
  const y = 70 * Math.sin(t)
  const depth = Math.sin(t) + 0.8 * Math.sin(2 * t + 0.28)
  const angle = (540 * index) / count - 19
  return {
    index,
    depth,
    transform: `translate(${x.toFixed(2)} ${y.toFixed(2)}) rotate(${angle.toFixed(2)})`,
    ink: `hsl(${Math.round(223 + depth * 3)} 91% ${Math.round(56 - 10 * depth)}%)`,
    opacity: (0.62 + 0.17 * depth).toFixed(2),
  }
}).sort((a, b) => a.depth - b.depth)
</script>
<script setup lang="ts">
const lines = contours
</script>
<template>
  <div class="flow" aria-hidden="true">
    <svg viewBox="-300 -206 600 412" class="ribbon">
      <g transform="rotate(-16)" fill="white" fill-opacity=".021" stroke-width="1.15">
        <ellipse
          v-for="line in lines"
          :key="line.index"
          :transform="line.transform"
          rx="118"
          ry="35"
          :stroke="line.ink"
          :stroke-opacity="line.opacity"
        />
      </g>
    </svg>
  </div>
</template>
<style scoped>
.flow {
  pointer-events: none;
  width: 100%;
}
.ribbon {
  width: 100%;
  display: block;
  overflow: visible;
}
@media (min-width: 761px) and (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (forced-colors: none) {
  .ribbon {
    transition: transform 0.56s cubic-bezier(0.22, 0.62, 0.23, 1);
    transform: translate(var(--offset-x, 0px), var(--offset-y, 0px)) rotate(var(--tilt, 0deg));
  }
}
@media (forced-colors: active) {
  .flow {
    display: none;
  }
}
</style>
