<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft, ArrowUpRight, Flag, BadgeCheck } from '@lucide/vue'
import ToolIcon from '@/components/tools/ToolIcon.vue'
import { useAccount } from '@/lib/account'
import { useResource, beijing } from '@/lib/club'
import { useWrite } from '@/lib/collection'
import { domain, type Tool } from '@/lib/tools'
import { Button } from '@/components/ui/button'
import SwipeDeck from '@/components/SwipeDeck.vue'
import StatePanel from '@/components/ui/StatePanel.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
const route = useRoute(),
  account = useAccount()
const {
  data: tool,
  error,
  loading,
  load,
} = useResource<Tool>(('/api/v1/tools/' + route.params.id) as `/api/v1/${string}`)
const { save, problem, busy, message } = useWrite()
const report = ref(''),
  started = ref(false),
  target = ref<Tool>()
function start(t: Tool) {
  target.value = t
  started.value = true
}
async function submit() {
  const t = target.value
  if (!t) return
  const id = await save(
    `/api/v1/tools/${t.id}/feedback`,
    { version: t.version, problem: report.value.trim() },
    'POST',
    true,
  )
  if (id) {
    started.value = false
    report.value = ''
    message.value = '已收到反馈，核查结果可在我的反馈中查看。'
  }
}
function refresh() {
  if (!document.hidden) void load()
}
onMounted(() => document.addEventListener('visibilitychange', refresh))
onUnmounted(() => document.removeEventListener('visibilitychange', refresh))
</script>
<template>
  <div class="wrap pt-1 pb-1 sm:py-10 detail wrap-anywhere">
    <RouterLink
      class="back inline-flex items-center gap-2 min-h-11 text-action"
      aria-label="返回工具目录"
      to="/tools"
      ><ArrowLeft class="size-4" aria-hidden="true" /><span>返回工具目录</span></RouterLink
    >
    <StatePanel v-if="error" kind="error" title="工具暂不可用" :description="error" :retry="load" />
    <StatePanel v-else-if="loading && !tool" kind="loading" title="正在核对工具信息…" />
    <template v-else-if="tool">
      <header class="flex items-center gap-4 my-2 sm:my-8">
        <ToolIcon :name="tool.name" :category="tool.category" />
        <div class="min-w-0">
          <span class="text-action text-sm font-medium">{{ tool.module_name }}</span>
          <h1 class="text-2xl sm:text-4xl mt-1">{{ tool.name }}</h1>
        </div>
      </header>
      <SwipeDeck label="工具信息">
        <div class="grid md:grid-cols-[1.4fr_1fr] gap-5 md:gap-8 items-start panels">
          <section class="sheet" data-slide="使用指南">
            <p class="font-medium text-lg">{{ tool.summary }}</p>
            <div class="flex flex-wrap gap-2 mt-3">
              <span v-for="tag in tool.tags" :key="tag" class="badge">{{ tag }}</span>
            </div>
            <div class="my-3 sm:my-5 border-t border-line"></div>
            <h2>适用场景</h2>
            <p class="copy">{{ tool.scenario }}</p>
            <h2>首次操作</h2>
            <p class="copy whitespace-pre-line">{{ tool.steps }}</p>
            <p class="text-sm text-muted mb-3">
              {{ tool.fee }} · {{ tool.requires_login ? '需登录原站' : '无需登录' }}
            </p>
            <Button v-if="domain(tool.url)" class="w-full" as-child>
              <a
                :href="'/api/v1/tools/' + tool.id + '/visit?version=' + tool.version"
                target="_blank"
                rel="noopener noreferrer"
                class="flex-wrap"
                >访问 {{ domain(tool.url) }} <ArrowUpRight aria-hidden="true"
              /></a>
            </Button>
          </section>
          <section class="sheet" data-slide="核验与反馈">
            <h2 class="flex items-center gap-2">
              <BadgeCheck class="text-action size-5" aria-hidden="true" />核验信息 ·
              {{ tool.exempt ? '免审发布' : '审核收录' }}
            </h2>
            <dl class="my-4 grid gap-2 text-sm">
              <div>
                <dt>核对日期</dt>
                <dd>{{ beijing(tool.checked_at).slice(0, 10) }}</dd>
              </div>
              <div>
                <dt>费用</dt>
                <dd>{{ tool.fee }}</dd>
              </div>
              <div>
                <dt>原站账号</dt>
                <dd>{{ tool.requires_login ? '需要登录' : '无需登录' }}</dd>
              </div>
            </dl>
            <p class="text-sm text-muted">工具原址</p>
            <p class="text-sm mt-1 select-all">{{ tool.url }}</p>
            <p class="text-sm mt-3 text-muted">
              原站可能调整使用条款。请勿上传密码、密钥或私人资料。
            </p>
            <div class="mt-5 border-t border-line pt-4">
              <FeedbackNote :problem="problem" :message="message" />
              <RouterLink
                v-if="message"
                to="/me/tool-feedback"
                class="min-h-11 inline-flex items-center text-action"
                >我的反馈 →</RouterLink
              >
              <Button v-else-if="!account.profile" as-child variant="outline"
                ><RouterLink :to="{ path: '/login', query: { next: route.path } }"
                  >登录后反馈失效</RouterLink
                ></Button
              >
              <Button v-else-if="!started" variant="outline" @click="start(tool)"
                ><Flag aria-hidden="true" />反馈失效</Button
              >
              <form
                v-else-if="target?.version === tool.version"
                class="grid gap-3"
                @submit.prevent="submit"
              >
                <label class="editor-field"
                  >问题说明<textarea
                    required
                    maxlength="300"
                    rows="3"
                    v-model="report"
                    class="editor-control"
                    placeholder="例如，原站无法打开或费用已调整"
                  ></textarea>
                </label>
                <Button :disabled="busy || !report.trim()">提交反馈</Button>
              </form>
              <div v-else>
                工具已更新，请核对新地址后再提交。<Button variant="link" @click="start(tool)"
                  >重新确认</Button
                >
              </div>
            </div>
          </section>
        </div>
      </SwipeDeck>
    </template>
  </div>
</template>
<style scoped>
.detail {
  max-width: 970px;
}
.sheet {
  min-width: 0;
  padding: clamp(18px, 3vw, 32px);
}
h2 {
  font-size: 17px;
}
.copy {
  color: #485169;
  margin: 7px 0 22px;
  line-height: 1.75;
}
dl div {
  display: flex;
  justify-content: space-between;
  gap: 16px;
}
dt {
  color: var(--color-muted);
  flex: none;
}
@media (max-width: 639px) {
  .panels {
    display: contents;
  }
  .sheet {
    padding: 16px;
  }
  .copy {
    font-size: 15px;
    margin-block: 5px 12px;
  }
}
@media (max-width: 639px) and (max-height: 700px) {
  .detail:has(header) {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr);
    align-items: center;
  }
  .detail:has(header) > :last-child {
    grid-column: 1 / -1;
  }
  header {
    margin-block: 0 4px;
    gap: 10px;
  }
  .detail:has(header) .back span,
  header span {
    display: none;
  }
  .sheet {
    padding: 12px;
  }
  .copy {
    margin-block: 2px 8px;
    line-height: 1.5;
  }
}
</style>
