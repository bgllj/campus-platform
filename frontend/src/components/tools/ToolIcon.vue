<script setup lang="ts">
import { computed } from 'vue'
import {
  Braces,
  Terminal,
  BookOpen,
  PenTool,
  Trophy,
  FileText,
  GitBranch,
  Regex,
  Palette,
  Network,
  Layers3,
} from '@lucide/vue'
import type { ToolCategory } from '@/lib/tools'
const props = defineProps<{ category: ToolCategory; name: string }>()
const icon = computed(() => {
  const s = props.name.toLowerCase()
  if (s.includes('json')) return Braces
  if (s.includes('git')) return GitBranch
  if (s.includes('regex') || s.includes('正则')) return Regex
  if (/色彩|配色|color/.test(s)) return Palette
  if (/图表|流程图|diagram|mermaid/.test(s)) return Network
  if (/文档|markdown|文稿/.test(s)) return FileText
  if (/笔记|wiki|教程/.test(s)) return BookOpen
  return (
    { development: Terminal, contest: Trophy, collaboration: PenTool }[props.category] ?? Layers3
  )
})
</script>
<template>
  <span class="tool-symbol" :class="category" aria-hidden="true"
    ><component :is="icon" :stroke-width="1.85"
  /></span>
</template>
<style scoped>
.tool-symbol {
  --tint: #2553df;
  --wash: #e1ebff;
  width: 50px;
  height: 50px;
  flex: none;
  display: grid;
  place-items: center;
  position: relative;
  overflow: hidden;
  border-radius: 15px;
  background: linear-gradient(135deg, #fff, var(--wash) 85%);
  color: var(--tint);
  box-shadow:
    inset 0 0 0 1px color-mix(in srgb, var(--tint) 13%, transparent),
    0 3px 6px #18255c08;
}
.tool-symbol::after {
  content: '';
  position: absolute;
  inset: auto -12px -16px auto;
  width: 40px;
  height: 40px;
  border: 1px solid currentColor;
  border-radius: 50%;
  opacity: 0.11;
  box-shadow:
    0 0 0 5px var(--wash),
    0 0 0 6px currentColor;
}
.tool-symbol svg {
  width: 53%;
  height: 53%;
  z-index: 1;
}
.contest {
  --tint: #a2530c;
  --wash: #ffefcd;
}
.collaboration {
  --tint: #007467;
  --wash: #d5f7ef;
}
</style>
