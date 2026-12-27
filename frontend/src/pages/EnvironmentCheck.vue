<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { RefreshCw, CircleCheck, TriangleAlert, LoaderCircle, ArrowUpRight } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { fetchVersion } from '@/lib/version'
import { checkReadiness } from '@/lib/health'
import { ApiFailure } from '@/lib/api'
const checking = ref(true)
const version = ref('')
const ready = ref(false)
const requestId = ref<string>()
const controller = new AbortController()
onUnmounted(() => controller.abort())
async function check() {
  checking.value = true
  requestId.value = undefined
  try {
    const [api, database] = await Promise.allSettled([
      fetchVersion(controller.signal),
      checkReadiness(controller.signal),
    ])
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
  <div class="wrap page-section">
    <h1>服务状态</h1>
    <p class="mt-2 mb-6 text-muted">检查接口连接、数据库和迁移版本。</p>
    <section class="sheet checks" aria-label="服务检查">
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
    <a
      class="inline-flex min-h-11 items-center gap-1 text-action hover:underline"
      href="/api/v1/openapi.json"
      target="_blank"
      rel="noopener noreferrer"
      >查看 OpenAPI 文档 <ArrowUpRight class="size-4" aria-hidden="true"
    /></a>
  </div>
</template>
<style scoped>
.checks {
  display: grid;
  gap: 24px;
  padding: clamp(20px, 3vw, 36px);
  margin-bottom: 16px;
  align-items: center;
}
.services {
  display: grid;
  gap: 20px;
}
.checks h2 {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 18px;
}
.checks p {
  font-size: 14px;
  color: var(--color-muted);
  margin-top: 6px;
  overflow-wrap: anywhere;
}
@media (min-width: 640px) {
  .services {
    grid-template-columns: 1fr 1fr;
  }
}
@media (min-width: 900px) {
  .checks {
    grid-template-columns: 1fr auto;
  }
}
a {
  color: var(--color-action);
}
</style>
