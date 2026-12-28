<script setup lang="ts">
// A family of Bézier curves forms a static mesh. Only the light moves.
const lines = Array.from({ length: 28 }, (_, i) => {
  const t = i / 27
  return `M-50 ${225 + 155 * t}
 C160 ${283 + 205 * t} 205 ${547 - 117 * t} 469 ${463 - 11 * t}
 S766 ${157 + 287 * t} 955 ${223 + 129 * t}
 S1188 ${482 - 235 * t} 1490 ${65 + 182 * t}`
})
</script>
<template>
  <div aria-hidden="true" class="signal">
    <svg class="waves" viewBox="0 0 1440 480" preserveAspectRatio="none" fill="none">
      <defs>
        <linearGradient id="traces" x1="0" x2="1">
          <stop stop-color="#709f8a" stop-opacity=".44" />
          <stop offset=".19" stop-color="#709f8a" stop-opacity=".09" />
          <stop offset=".41" stop-color="#77a992" stop-opacity=".4" />
          <stop offset=".63" stop-color="#f99d50" stop-opacity=".58" />
          <stop offset=".82" stop-color="#ed7536" stop-opacity=".25" />
          <stop offset="1" stop-color="#ed7536" stop-opacity=".5" />
        </linearGradient>
      </defs>
      <path
        v-for="line in lines"
        :key="line"
        :d="line"
        stroke="url(#traces)"
        stroke-width=".8"
        vector-effect="non-scaling-stroke"
      />
    </svg>
    <div class="light"></div>
  </div>
</template>
<style scoped>
.signal {
  position: absolute;
  inset: 0;
  overflow: hidden;
  z-index: -1;
  pointer-events: none;
  background:
    radial-gradient(ellipse 44% 87% at 83% 46%, #ffd9ae95, transparent 92%),
    radial-gradient(ellipse 47% 68% at 14% 102%, #c3e1d29c, transparent 97%), #faf7ed;
}
.signal::before,
.light {
  content: '';
  position: absolute;
  inset: 0;
  background-position: center;
  background-size: 22px 22px;
  background-image: radial-gradient(#91867447 0.85px, transparent 1px);
}
.waves {
  position: absolute;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
}
.light {
  opacity: 0;
  background-image: radial-gradient(#ef7731 1.5px, transparent 1.9px);
  mask-image: radial-gradient(
    circle 172px at var(--light-x, 50%) var(--light-y, 50%),
    black,
    transparent
  );
  transition: opacity 0.22s ease;
}
.light::after {
  content: '';
  position: absolute;
  inset: 0;
  background: radial-gradient(
    circle 160px at var(--light-x) var(--light-y),
    #ffbd6366,
    transparent
  );
}
[data-lit] .light {
  opacity: 1;
}
.poster .waves {
  opacity: 0.8;
  height: 74%;
  width: 150%;
  left: -44%;
  bottom: -3%;
}
@media (max-width: 639px) {
  .waves {
    height: 52%;
    width: 150%;
    left: -39%;
  }
  .signal {
    background:
      radial-gradient(ellipse 76% 40% at 67% 81%, #ffdbb3, transparent),
      radial-gradient(ellipse 77% 37% at 0 83%, #cde6d8b8, transparent), #faf7ed;
  }
  .poster .waves {
    height: 100%;
  }
}
@media (forced-colors: active) {
  .signal {
    display: none;
  }
}
</style>
