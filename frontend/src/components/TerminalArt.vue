<script setup lang="ts">
import terminal from '@/assets/terminal.svg'
</script>
<template>
  <div aria-hidden="true" class="terminal-art">
    <svg class="orbit" viewBox="0 0 580 440" fill="none">
      <g transform="rotate(-19 285 219)" stroke="#9f7546">
        <ellipse cx="285" cy="219" rx="337" ry="137" opacity=".43" />
        <ellipse cx="285" cy="219" rx="353" ry="149" opacity=".42" stroke-dasharray="2 7" />
        <circle cx="-52" cy="219" r="6" fill="#ff843f" stroke="#905128" stroke-width="1.5" />
        <circle cx="572" cy="147" r="5" fill="#fff7e7" />
        <circle cx="600" cy="170" r="3" stroke="none" fill="#b06c33" />
      </g>
      <g stroke="#567863" stroke-width="2">
        <path d="M39 61h16M47 53v16M555 385h13m-6.5-6.5v13" />
        <path d="M-57 180h10m-5-5v10M517 25h10m-5-5v10" opacity=".55" />
      </g>
      <g fill="#ef722e">
        <path d="M3 145h9v9H3zM574 290h10v10h-10z" />
        <path d="M18 132h5v5h-5zM565 306h6v6h-6z" opacity=".6" />
      </g>
    </svg>
    <div class="machine">
      <img :src="terminal" alt="" width="580" height="440" fetchpriority="high" draggable="false" />
    </div>
  </div>
</template>
<style scoped>
.terminal-art {
  position: relative;
  width: 100%;
  pointer-events: none;
  isolation: isolate;
}
.terminal-art::before {
  position: absolute;
  content: '';
  inset: auto 9% -2% 9%;
  height: 18%;
  background: radial-gradient(ellipse closest-side, #4f43262e, transparent);
}
.orbit {
  position: absolute;
  inset: 0;
  overflow: visible;
  width: 100%;
  height: 100%;
}
.machine {
  position: relative;
}
.terminal-art img {
  width: 100%;
  height: auto;
  position: relative;
}
@media (min-width: 761px) and (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) and (forced-colors: none) {
  .orbit,
  .machine {
    transition: transform 0.36s cubic-bezier(0.22, 0.62, 0.23, 1);
  }
  .machine {
    transform: translate(var(--offset-x, 0px), var(--offset-y, 0px));
  }
  /* Follows the CRT aperture in terminal.svg. One scan per pointer entry. */
  .machine::after {
    content: '';
    position: absolute;
    inset: 26.8% auto auto 28.9%;
    width: 30.1%;
    height: 21.6%;
    transform: skew(2deg, 3deg);
    border-radius: 10% / 17%;
    background: linear-gradient(transparent 15%, #b0ffcf30 42%, #d2ffe954 49%, transparent 51%)
      no-repeat;
    background-size: 100% 165%;
    opacity: 0;
  }
  [data-lit] .machine::after {
    animation: scan 1.2s ease-out;
  }
  @keyframes scan {
    0% {
      background-position: 0 150%;
      opacity: 0;
    }
    15% {
      opacity: 1;
    }
    100% {
      background-position: 0 -48%;
      opacity: 0;
    }
  }
  .orbit {
    transform: translate(calc(-1.32 * var(--offset-x, 0px)), calc(-1.32 * var(--offset-y, 0px)));
  }
}
@media (forced-colors: active) {
  .orbit {
    display: none;
  }
}
</style>
