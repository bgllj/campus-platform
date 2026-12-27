<script setup lang="ts">
import { ref, onMounted } from 'vue'
import {
  RefreshCw,
  CircleCheck,
  TriangleAlert,
  LoaderCircle,
  Terminal,
  ArrowUpRight,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { fetchVersion } from '@/lib/version'
import { checkReadiness } from '@/lib/health'
import { ApiFailure } from '@/lib/api'
import computer from '@/assets/workstation.svg'

const checking = ref(true)
const version = ref('')
const ready = ref(false)
const requestId = ref<string>()
async function check() {
  checking.value = true
  requestId.value = undefined
  try {
    const [api, database] = await Promise.allSettled([fetchVersion(), checkReadiness()])
    version.value = api.status === 'fulfilled' ? api.value : ''
    ready.value = database.status === 'fulfilled'
    const failure = [api, database].find(
      (item) => item.status === 'rejected' && item.reason instanceof ApiFailure,
    )
    if (failure?.status === 'rejected' && failure.reason instanceof ApiFailure)
      requestId.value = failure.reason.requestId
  } finally {
    checking.value = false
  }
}
function retry() {
  if (!checking.value) void check()
}
onMounted(check)
</script>
<template>
  <div class="shell">
    <header class="flex items-center justify-between">
      <div class="flex items-center gap-3 font-bold text-lg">
        <span class="mark"><Terminal aria-hidden="true" /></span>计算机协会
      </div>
      <span class="font-mono text-xs tracking-wider text-slate-600">DEV / 02</span>
    </header>
    <main>
      <div class="hero">
        <div>
          <p class="eyebrow">校园服务平台</p>
          <h1>开发环境检查</h1>
          <p class="description">检查接口连接、数据库和迁移版本。</p>
        </div>
        <img :src="computer" alt="" width="326" height="230" />
      </div>
      <section class="panel" aria-label="服务检查">
        <div role="status" aria-live="polite" class="min-w-0 grow">
          <h2 v-if="checking">
            <LoaderCircle aria-hidden="true" class="motion-safe:animate-spin" />正在检查
          </h2>
          <div v-else class="services">
            <div>
              <h2 v-if="version" class="text-emerald-800">
                <CircleCheck aria-hidden="true" />前后端已连通
              </h2>
              <h2 v-else class="text-red-800"><TriangleAlert aria-hidden="true" />暂时无法连接</h2>
              <p v-if="version" class="font-mono">API · v{{ version }}</p>
              <p v-else>请检查 API 和开发代理。</p>
            </div>
            <div>
              <h2 v-if="ready" class="text-emerald-800">
                <CircleCheck aria-hidden="true" />数据库已就绪
              </h2>
              <h2 v-else class="text-amber-800">
                <TriangleAlert aria-hidden="true" />未确认数据库就绪
              </h2>
              <p v-if="ready">连接正常，迁移版本一致。</p>
              <p v-else>请检查服务连接及迁移状态。</p>
            </div>
          </div>
          <p v-if="requestId" class="break-all">
            请求编号 <code>{{ requestId }}</code>
          </p>
        </div>
        <Button class="h-11 cursor-pointer px-5" :disabled="checking" @click="retry"
          ><RefreshCw aria-hidden="true" />重新检查</Button
        >
      </section>
    </main>
    <footer>
      <a
        class="inline-flex min-h-11 items-center gap-1 text-primary hover:underline"
        href="/api/v1/openapi.json"
        target="_blank"
        rel="noopener noreferrer"
        >查看 OpenAPI 文档 <ArrowUpRight class="size-4" aria-hidden="true"
      /></a>
    </footer>
  </div>
</template>
