<script setup lang="ts">
import { ref } from 'vue'
import { ArrowRight, ArrowUpRight, X } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { directories } from '@/lib/sections'
import terminal from '@/assets/terminal.svg'
const info = ref<HTMLDialogElement>()
</script>
<template>
  <section class="paper-grid intro" aria-labelledby="club">
    <div class="wrap lead">
      <div class="pitch">
        <div class="hello" lang="en"><span aria-hidden="true">&gt;</span> Hello, World!</div>
        <h1 id="club">计算机协会<span aria-hidden="true"></span></h1>
        <p>和同学一起学编程、做项目、组队参赛。<br />从第一行代码开始，找到并肩探索的伙伴。</p>
        <Button size="lg" aria-haspopup="dialog" @click="info?.showModal()"
          >加入协会<ArrowUpRight aria-hidden="true"
        /></Button>
      </div>
      <img class="terminal" :src="terminal" alt="" width="580" height="440" fetchpriority="high" />
    </div>
  </section>
  <section aria-label="探索入口" class="wrap destinations">
    <RouterLink v-for="item in directories" :key="item.to" :to="item.to" class="destination">
      <img :src="item.art" alt="" width="154" height="120" />
      <div>
        <h2>{{ item.title }}</h2>
        <p>{{ item.description }}</p>
      </div>
      <ArrowRight class="arrow" aria-hidden="true" />
    </RouterLink>
  </section>
  <dialog
    ref="info"
    aria-labelledby="join-title"
    aria-describedby="join-text"
    class="join sheet shadow-dialog"
  >
    <div class="mb-4 flex items-center justify-between">
      <h2 id="join-title">加入协会</h2>
      <Button variant="ghost" size="icon" aria-label="关闭入会说明" @click="info?.close()"
        ><X aria-hidden="true"
      /></Button>
    </div>
    <p id="join-text">入会流程和官方通知渠道尚未公布，请稍后回到首页查看。</p>
    <p class="mt-3 text-sm text-muted">
      网站账号和协会会员身份相互独立。请勿在这里提交学号或身份证号。
    </p>
  </dialog>
</template>
<style scoped>
.intro {
  border-bottom: 1px solid var(--color-line);
}
.lead {
  display: grid;
  align-items: center;
  grid-template-columns: 1fr 1fr;
  gap: 24px;
  padding-block: clamp(36px, 4.2vw, 64px);
}
.hello {
  display: flex;
  align-items: center;
  gap: 10px;
  font: 700 clamp(18px, 1.65vw, 24px)/1.3 var(--font-mono);
  letter-spacing: -0.035em;
}
.hello span {
  color: var(--color-action);
}
.pitch h1 {
  font-size: clamp(48px, 5.65vw, 82px);
  letter-spacing: -0.045em;
  font-weight: 850;
  line-height: 1.25;
  margin: 15px 0 18px;
}
.pitch h1 span {
  display: inline-block;
  width: 0.43em;
  height: 0.105em;
  margin-left: 0.13em;
  background: var(--color-primary);
}
.pitch p {
  font-size: clamp(16px, 1.35vw, 19px);
  color: #48554b;
  line-height: 1.85;
  margin-bottom: 32px;
  text-wrap: pretty;
}
.pitch button {
  gap: 18px;
}
.terminal {
  width: 100%;
  height: auto;
  max-width: 560px;
  justify-self: end;
}
.destinations {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 24px;
  padding-block: clamp(34px, 4vw, 60px);
}
.destination {
  display: flex;
  gap: clamp(16px, 2vw, 32px);
  align-items: center;
  padding: 28px 32px 28px 24px;
  border: 1px solid #d4d7cb;
  background: #fffefa;
  border-radius: 12px;
  transition:
    background-color 0.16s,
    border-color 0.16s;
}
.destination img {
  width: 29%;
  max-width: 142px;
  height: auto;
  flex: none;
}
.destination h2 {
  font-size: clamp(22px, 2vw, 28px);
}
.destination p {
  font-size: 16px;
  color: var(--color-muted);
  margin-top: 8px;
}
.arrow {
  margin-left: auto;
  flex: none;
  transition: transform 0.16s;
}
.destination:hover,
.destination:focus-visible {
  background: #fff9ed;
  border-color: #ac9b7e;
}
.destination:hover .arrow {
  transform: translateX(4px);
}
.join {
  margin: auto;
  padding: 24px 28px 32px;
  color: var(--color-ink);
  width: min(calc(100% - 32px), 440px);
}
.join::backdrop {
  background: #17262070;
}
@media (max-width: 1023px) {
  .lead {
    grid-template-columns: 1.05fr 1fr;
    gap: 0;
  }

  .pitch p {
    font-size: 15px;
  }
  .destinations {
    gap: 16px;
  }
  .destination {
    padding: 24px 16px;
    gap: 12px;
  }
  .destination p {
    font-size: 14px;
  }
  .arrow {
    width: 20px;
  }
}
@media (max-width: 639px) {
  .lead {
    display: flex;
    flex-direction: column;
    padding: 34px 0 20px;
    gap: 12px;
  }
  .pitch {
    max-width: 396px;
    text-align: center;
  }
  .pitch p {
    margin: 0 auto 20px;
    font-size: 15px;
    line-height: 1.8;
    max-width: 322px;
  }
  .pitch h1 {
    margin: 10px 0 12px;
    font-size: clamp(40px, 12vw, 56px);
  }
  .hello {
    justify-content: center;
    font-size: 17px;
  }
  .terminal {
    width: min(80%, 304px);
  }
  .destinations {
    grid-template-columns: 1fr;
    gap: 14px;
    padding-block: 24px;
  }
  .destination {
    padding: 16px;
    gap: 14px;
  }
  .destination img {
    width: 24%;
    max-width: 100px;
  }
  .destination p {
    margin-top: 4px;
  }
  .destination h2 {
    font-size: 20px;
  }
}
</style>
