<template>
  <div aria-hidden="true" class="signal"></div>
</template>
<style scoped>
.signal {
  position: absolute;
  inset: 0;
  z-index: -1;
  pointer-events: none;
  background:
    radial-gradient(ellipse 52% 88% at 76% 64%, #e8efffcc, transparent 94%),
    linear-gradient(112deg, #fff 10%, #f7f9ff 100%);
}
.poster .signal {
  background: radial-gradient(ellipse at 57% 48%, #e4edff 0%, #f4f7ff 55%, #fafbff 86%);
}
.signal::after {
  content: '';
  position: absolute;
  inset: 0;
  opacity: 0;
  background: radial-gradient(
    circle 220px at var(--light-x, 50%) var(--light-y, 50%),
    #688eff21,
    transparent
  );
  transition: opacity 0.28s;
}
[data-lit] .signal::after {
  opacity: 1;
}
@media (forced-colors: active) {
  .signal {
    display: none;
  }
}
</style>
