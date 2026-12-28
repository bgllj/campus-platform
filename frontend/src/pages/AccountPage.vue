<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import {
  ArrowRight,
  ArrowLeft,
  Mail,
  Eye,
  EyeOff,
  LockKeyhole,
  UserRound,
  Activity,
  LoaderCircle,
  KeyRound,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import FormField from '@/components/ui/FormField.vue'
import AvatarChoice from '@/components/AvatarChoice.vue'
import { explain, readData } from '@/lib/api'
import { useAccount, emailValid, nicknameValid, returnPath } from '@/lib/account'
import SignalBackdrop from '@/components/SignalBackdrop.vue'
import TerminalArt from '@/components/TerminalArt.vue'
import './account.css'

const route = useRoute()
const router = useRouter()
const account = useAccount()
const page = computed(() => route.name)
const register = computed(() => page.value === 'register')
const reset = computed(() => page.value === 'reset')
const login = computed(() => page.value === 'login')
const email = ref('')
const password = ref('')
const nickname = ref('')
const code = ref('')
const consent = ref(false)
const showPassword = ref(false)
const busy = ref(false)
const sending = ref(false)
const message = ref('')
const problem = ref('')
const invalid = ref('')
const fieldError = ref('')
const remaining = ref(0)
let timer: ReturnType<typeof setInterval> | undefined
let sentUntil = 0
let sentTo = ''
let currentRequest = 0
const label = computed(() => (register.value ? '注册账号' : reset.value ? '重置密码' : '登录'))
const next = computed(() => returnPath(route.query.next))
const query = computed(() => (route.query.next ? { next: next.value } : {}))
function clearAlerts() {
  problem.value = ''
  message.value = ''
  invalid.value = ''
  fieldError.value = ''
}
function reject(id: string, notice: string) {
  invalid.value = id
  fieldError.value = notice
  document.getElementById(id)?.focus()
}
function checkEmail() {
  if (emailValid(email.value)) return true
  reject('email', '请输入数字 QQ 邮箱，例如 123456@qq.com。')
  return false
}
function tick() {
  remaining.value =
    sentTo === email.value.trim().toLowerCase()
      ? Math.max(0, Math.ceil((sentUntil - Date.now()) / 1000))
      : 0
}
onMounted(() => (timer = setInterval(tick, 1000)))
onUnmounted(() => {
  currentRequest++
  clearInterval(timer)
})
watch(
  page,
  () => {
    currentRequest++
    clearAlerts()
    password.value = code.value = nickname.value = ''
    consent.value = showPassword.value = busy.value = sending.value = false
    if (login.value) {
      message.value = account.note
      account.note = ''
    }
  },
  { immediate: true },
)
watch(email, () => {
  code.value = ''
  tick()
})
async function send() {
  if (sending.value || busy.value || remaining.value) return
  clearAlerts()
  if (!checkEmail()) return
  const n = ++currentRequest
  sending.value = true
  const address = email.value.trim().toLowerCase()
  try {
    await readData('/api/v1/auth/codes', {
      method: 'POST',
      body: { email: address, purpose: register.value ? 'register' : 'reset' },
    })
    sentTo = address
    sentUntil = Date.now() + 60000
    tick()
    if (n === currentRequest)
      message.value = '请求已受理。若邮箱符合条件，请在 5 分钟内查收并填写验证码。'
  } catch (error) {
    if (n === currentRequest) problem.value = explain(error, 'code')
  } finally {
    if (n === currentRequest) sending.value = false
  }
}
async function submit() {
  if (busy.value || sending.value) return
  clearAlerts()
  if (!checkEmail()) return
  if (!login.value && !/^\d{6}$/.test(code.value)) return reject('code', '请输入 6 位数字验证码。')
  if (register.value && !nicknameValid(nickname.value))
    return reject(
      'nickname',
      '昵称需为 1 至 24 个字符，请使用文字、少量数字或连接符，避免联系方式。',
    )
  if ([...password.value].length < 12 || [...password.value].length > 128)
    return reject('password', '密码长度需为 12 至 128 个字符。')
  const n = ++currentRequest
  busy.value = true
  const address = email.value.trim()
  try {
    if (login.value) {
      await readData('/api/v1/auth/login', {
        method: 'POST',
        body: { email: address, password: password.value },
      })
      account.announceChange()
      if (n === currentRequest) {
        password.value = ''
        await router.replace(next.value)
      }
    } else {
      if (register.value)
        await readData('/api/v1/auth/register', {
          method: 'POST',
          body: {
            email: address,
            code: code.value,
            password: password.value,
            nickname: nickname.value.trim(),
            avatar_consent: consent.value,
          },
        })
      else {
        await readData('/api/v1/auth/password-resets', {
          method: 'POST',
          body: { email: address, code: code.value, new_password: password.value },
        })
        account.announceChange()
      }
      if (n === currentRequest) {
        account.note = register.value
          ? '注册成功，请使用新账号登录。'
          : '密码已重置，所有设备已退出，请重新登录。'
        await router.replace({ path: '/login', query: query.value })
      }
    }
  } catch (error) {
    if (n === currentRequest) problem.value = explain(error, String(page.value))
  } finally {
    if (n === currentRequest) busy.value = false
  }
}
</script>
<template>
  <div class="identity">
    <div class="poster" data-light="scene">
      <SignalBackdrop />
      <RouterLink to="/" class="wordmark" aria-label="计算机协会首页"
        ><img src="/mark.svg" alt="" width="40" height="40" />计算机协会</RouterLink
      >
      <div class="poster-art">
        <TerminalArt />
        <div class="greeting" lang="en">Hello, World!<span aria-hidden="true"></span></div>
      </div>
      <div class="poster-foot" aria-hidden="true">
        <span>+</span><span class="stripes"></span><span>+</span>
      </div>
    </div>
    <div class="account-side">
      <div class="account-box">
        <RouterLink v-if="!login" :to="{ path: '/login', query }" class="back"
          ><ArrowLeft aria-hidden="true" />返回登录</RouterLink
        >
        <h1>{{ login ? '欢迎回来' : route.meta.title }}</h1>
        <p class="sub" v-if="login">登录你的计算机协会账号</p>
        <p class="sub" v-else-if="register">使用数字 QQ 邮箱注册，每个邮箱仅限一个账号。</p>
        <p class="sub" v-else>验证注册邮箱后，设置新的登录密码。</p>
        <form novalidate @submit.prevent="submit" @input="clearAlerts">
          <FormField
            id="email"
            v-model="email"
            :icon="Mail"
            label="QQ 邮箱"
            :error="invalid === 'email' ? fieldError : ''"
            type="email"
            placeholder="请输入数字 QQ 邮箱"
            autocomplete="username"
            required
            maxlength="71"
            :disabled="busy || sending"
          />
          <FormField
            v-if="!login"
            id="code"
            v-model="code"
            :icon="KeyRound"
            label="邮箱验证码"
            :error="invalid === 'code' ? fieldError : ''"
            placeholder="6 位数字"
            maxlength="6"
            inputmode="numeric"
            autocomplete="one-time-code"
            required
            :disabled="busy"
          >
            <button
              type="button"
              class="send"
              :disabled="sending || busy || remaining > 0"
              @click="send"
            >
              {{ remaining ? remaining + ' 秒后重发' : sending ? '发送中…' : '发送验证码' }}
            </button>
          </FormField>
          <FormField
            v-if="register"
            id="nickname"
            v-model="nickname"
            :icon="UserRound"
            label="昵称"
            :error="invalid === 'nickname' ? fieldError : ''"
            autocomplete="nickname"
            placeholder="在协会里怎么称呼你"
            required
            maxlength="24"
            :disabled="busy"
          />
          <FormField
            id="password"
            v-model="password"
            :icon="LockKeyhole"
            :label="reset ? '新密码' : '密码'"
            :error="invalid === 'password' ? fieldError : ''"
            :type="showPassword ? 'text' : 'password'"
            :placeholder="login ? '请输入密码' : '12 至 128 个字符'"
            :autocomplete="login ? 'current-password' : 'new-password'"
            required
            :disabled="busy"
          >
            <template #link
              ><RouterLink v-if="login" :to="{ path: '/reset', query }"
                >忘记密码？</RouterLink
              ></template
            >
            <button
              type="button"
              :aria-label="showPassword ? '隐藏密码' : '显示密码'"
              @click="showPassword = !showPassword"
            >
              <EyeOff v-if="showPassword" aria-hidden="true" /><Eye v-else aria-hidden="true" />
            </button>
          </FormField>
          <AvatarChoice v-if="register" v-model="consent" :disabled="busy" />
          <FeedbackNote :problem="problem" :message="message" />
          <Button size="lg" type="submit" class="mt-1.5 w-full gap-3" :disabled="busy || sending">
            <LoaderCircle v-if="busy" class="motion-safe:animate-spin" aria-hidden="true" />{{
              busy ? '处理中…' : label
            }}<ArrowRight v-if="!busy" aria-hidden="true" />
          </Button>
          <p v-if="login" class="switch">
            还没有账号？<RouterLink :to="{ path: '/register', query }">注册账号</RouterLink>
          </p>
        </form>
      </div>
      <RouterLink class="status-link" to="/dev"><Activity aria-hidden="true" />服务状态</RouterLink>
    </div>
  </div>
</template>
