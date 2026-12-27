<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { RefreshCw, CircleCheck, TriangleAlert, LoaderCircle, Terminal } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { fetchVersion } from '@/lib/version'
import computer from '@/assets/workstation.svg'

const state = ref<'idle' | 'loading' | 'online' | 'offline'>('idle')
const version = ref('')
async function check() {
  if (state.value === 'loading') return
  state.value = 'loading'
  try {
    version.value = await fetchVersion()
    state.value = 'online'
  } catch {
    state.value = 'offline'
  }
}
onMounted(check)
</script>

<template>
  <div class="shell">
    <header class="flex items-center justify-between">
      <div class="flex items-center gap-3 font-bold text-lg">
        <span class="mark"><Terminal aria-hidden="true" /></span>计算机协会
      </div>
      <span class="font-mono text-xs tracking-wider text-slate-600">DEV / 01</span>
    </header>
    <main>
      <div class="hero">
        <div>
          <p class="eyebrow">校园服务平台</p>
          <h1>开发环境检查</h1>
          <p class="description">在本地验证前端能否通过开发代理访问 Rust 服务。</p>
        </div>
        <img :src="computer" alt="" width="326" height="230" />
      </div>
      <section aria-label="接口检查" class="panel">
        <div role="status" aria-live="polite">
          <h2 v-if="state === 'online'" class="text-emerald-800">
            <CircleCheck aria-hidden="true" />前后端已连通
          </h2>
          <h2 v-else-if="state === 'offline'" class="text-red-800">
            <TriangleAlert aria-hidden="true" />暂时无法连接
          </h2>
          <h2 v-else>
            <LoaderCircle aria-hidden="true" class="motion-safe:animate-spin" />正在连接
          </h2>
          <p v-if="state === 'offline'">请检查本地 API 服务及代理配置后重试。</p>
          <p v-else class="font-mono">
            GET /api/v1/version <span v-if="state === 'online'">· v{{ version }}</span>
          </p>
        </div>
        <Button class="h-11 cursor-pointer px-5" :disabled="state === 'loading'" @click="check"
          ><RefreshCw aria-hidden="true" />重新检查</Button
        >
      </section>
    </main>
    <footer>此页仅检查开发连接，数据库请通过独立命令验证。</footer>
  </div>
</template>
