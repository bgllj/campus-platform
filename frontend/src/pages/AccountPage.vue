<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  ArrowRight,
  ArrowLeft,
  Mail,
  Eye,
  EyeOff,
  LockKeyhole,
  UserRound,
  LogOut,
  BadgeCheck,
  Activity,
  LoaderCircle,
  KeyRound,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { ApiFailure, readData } from '@/lib/api'
import { useAccount, emailValid, nicknameValid, returnPath } from '@/lib/account'
import computer from '@/assets/terminal.svg'
import './account.css'

const route = useRoute()
const router = useRouter()
const account = useAccount()
const page = computed(() => route.name)
const register = computed(() => page.value === 'register')
const reset = computed(() => page.value === 'reset')
const login = computed(() => page.value === 'login')
const member = computed(() => page.value === 'me')
const title = computed(() =>
  register.value ? '创建账号' : reset.value ? '找回密码' : member.value ? '个人资料' : '欢迎回来',
)
const email = ref('')
const password = ref('')
const nickname = ref('')
const code = ref('')
const consent = ref(false)
const showPassword = ref(false)
const busy = ref(false)
const sending = ref(false)
const loading = ref(true)
const message = ref('')
const problem = ref('')
const broken = ref(false)
const remaining = ref(0)
let timer: ReturnType<typeof setInterval> | undefined
let sentUntil = 0
let sentTo = ''
let active = true
let validation = 0
const label = computed(() =>
  register.value ? '注册账号' : reset.value ? '重置密码' : member.value ? '保存修改' : '登录',
)
const unchanged = computed(
  () =>
    account.profile?.nickname === nickname.value.trim() &&
    account.profile.avatar_consent === consent.value,
)
const avatar = computed(() =>
  consent.value && !broken.value ? account.profile?.avatar_path : null,
)
const next = computed(() => returnPath(route.query.next))

function clearAlerts() {
  problem.value = ''
  message.value = ''
}
function invalidate() {
  clearAlerts()
  code.value = ''
  password.value = ''
  showPassword.value = false
  consent.value = false
  nickname.value = ''
  broken.value = false
}
function explain(error: unknown, action: string) {
  if (error instanceof ApiFailure) {
    const id = error.requestId ? '（请求编号 ' + error.requestId + '）' : ''
    if (error.status === 429) return '操作过于频繁，请稍后再试。'
    if (error.status === 401)
      return action === 'login' ? '邮箱或密码不正确，或账号暂不可用。' : '登录已失效，请重新登录。'
    if (error.status === 403) return '安全验证未通过，请刷新页面后重试。'
    if (error.status === 422)
      return action === 'code'
        ? '请使用数字 QQ 邮箱。'
        : action === 'me'
          ? '请检查昵称格式。'
          : '验证码无效或已过期，请核对邮箱和验证码。'
    return '服务暂不可用，请稍后重试。' + id
  }
  return '无法连接服务，请检查网络后重试。'
}
async function sync(initial = true) {
  if (busy.value || sending.value) return
  const previous = account.profile?.id
  const n = ++validation
  if (initial) {
    invalidate()
    loading.value = true
  }
  const current = page.value
  try {
    if (current === 'me' || current === 'login') {
      await account.restore()
      if (!active || validation !== n) return
      if (member.value && !account.profile) {
        await router.replace({ path: '/login', query: { next: '/me' } })
        message.value = '请先登录后查看个人资料。'
      } else if (login.value && account.profile) {
        await router.replace(next.value)
      } else if (account.profile && (initial || previous !== account.profile.id)) {
        clearAlerts()
        broken.value = false
        nickname.value = account.profile.nickname
        consent.value = account.profile.avatar_consent
      }
    }
  } catch (error) {
    if (n === validation) problem.value = explain(error, 'restore')
  } finally {
    if (n === validation) loading.value = false
  }
}
function recheck() {
  if (document.visibilityState === 'visible' && member.value) void sync(false)
}
function tick() {
  remaining.value =
    sentTo === email.value.trim().toLowerCase()
      ? Math.max(0, Math.ceil((sentUntil - Date.now()) / 1000))
      : 0
}
onMounted(() => {
  void sync()
  document.addEventListener('visibilitychange', recheck)
  window.addEventListener('pageshow', recheck)
  timer = setInterval(tick, 1000)
})
watch(
  () => route.name,
  () => {
    busy.value = false
    sending.value = false
    void sync()
  },
)
watch(email, () => {
  code.value = ''
  tick()
})
watch(
  title,
  () => {
    document.title = title.value + ' · 计算机协会'
  },
  { immediate: true },
)
onUnmounted(() => {
  active = false
  document.removeEventListener('visibilitychange', recheck)
  window.removeEventListener('pageshow', recheck)
  clearInterval(timer)
})
function checkEmail() {
  if (emailValid(email.value)) return true
  problem.value = '请输入数字 QQ 邮箱，例如 123456@qq.com。'
  return false
}
async function send() {
  if (sending.value || busy.value || remaining.value) return
  clearAlerts()
  if (!checkEmail()) return
  sending.value = true
  const current = page.value
  const address = email.value.trim().toLowerCase()
  try {
    await readData('/api/v1/auth/codes', {
      method: 'POST',
      body: { email: address, purpose: register.value ? 'register' : 'reset' },
    })
    sentTo = address
    sentUntil = Date.now() + 60000
    tick()
    if (page.value === current)
      message.value = '请求已受理。若邮箱符合条件，请在 5 分钟内查收并填写验证码。'
  } catch (error) {
    if (page.value === current) problem.value = explain(error, 'code')
  } finally {
    sending.value = false
  }
}
async function goLogin(note: string) {
  account.clear()
  await router.replace('/login')
  message.value = note
}
async function submit() {
  if (busy.value || sending.value) return
  clearAlerts()
  if (!member.value && !checkEmail()) return
  if ((register.value || reset.value) && !/^\d{6}$/.test(code.value)) {
    problem.value = '请输入 6 位数字验证码。'
    return
  }
  if ((register.value || member.value) && !nicknameValid(nickname.value)) {
    problem.value = '昵称需为 1 至 24 个字符，请使用文字、少量数字或连接符，避免联系方式。'
    return
  }
  if (!member.value && ([...password.value].length < 12 || [...password.value].length > 128)) {
    problem.value = '密码长度需为 12 至 128 个字符。'
    return
  }
  busy.value = true
  const current = String(page.value)
  const address = email.value.trim()
  try {
    if (member.value) {
      await account.save(nickname.value.trim(), consent.value)
      nickname.value = account.profile?.nickname ?? ''
      broken.value = false
      message.value = '个人资料已保存。'
    } else if (login.value) {
      await readData('/api/v1/auth/login', {
        method: 'POST',
        body: { email: address, password: password.value },
      })
      password.value = ''
      if (page.value === current) await router.replace(next.value)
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
      else
        await readData('/api/v1/auth/password-resets', {
          method: 'POST',
          body: { email: address, code: code.value, new_password: password.value },
        })
      if (page.value === current)
        await goLogin(
          register.value
            ? '注册成功，请使用新账号登录。'
            : '密码已重置，所有设备已退出，请重新登录。',
        )
    }
  } catch (error) {
    if (page.value !== current) return
    if (member.value && error instanceof ApiFailure && error.status === 401)
      await goLogin('登录已失效，请重新登录。')
    else problem.value = explain(error, current)
  } finally {
    busy.value = false
  }
}
async function logout() {
  if (busy.value) return
  busy.value = true
  clearAlerts()
  try {
    await readData('/api/v1/auth/logout', {
      method: 'POST',
      body: {},
      csrf: account.profile?.csrf_token,
    })
    email.value = ''
    await goLogin('已安全退出。')
  } catch (error) {
    if (error instanceof ApiFailure && error.status === 401) await goLogin('已退出。')
    else problem.value = explain(error, 'logout')
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <main class="identity">
    <div class="poster">
      <RouterLink to="/" class="wordmark"
        ><img src="/mark.svg" alt="" width="40" height="40" />计算机协会</RouterLink
      >
      <div class="poster-art">
        <img :src="computer" alt="" width="580" height="440" />
        <div class="greeting" lang="en">Hello, World!<span aria-hidden="true"></span></div>
      </div>
      <div class="poster-foot" aria-hidden="true">
        <span>+</span><span class="stripes"></span><span>+</span>
      </div>
    </div>
    <div class="account-side">
      <div class="account-box">
        <RouterLink v-if="reset || register" to="/login" class="back"
          ><ArrowLeft />返回登录</RouterLink
        >
        <h1>{{ title }}</h1>
        <p class="sub" v-if="login">登录你的计算机协会账号</p>
        <p class="sub" v-else-if="register">使用数字 QQ 邮箱注册，每个邮箱仅限一个账号。</p>
        <p class="sub" v-else-if="reset">验证注册邮箱后，设置新的登录密码。</p>
        <p class="sub" v-else>管理你的昵称与头像授权。</p>
        <div class="pending" v-if="loading" role="status">
          <LoaderCircle class="motion-safe:animate-spin" />正在确认登录状态
        </div>
        <form v-else-if="!member || account.profile" novalidate @submit.prevent="submit">
          <div class="profile" v-if="member">
            <img v-if="avatar" :src="avatar" alt="个人头像" @error="broken = true" />
            <span v-else class="fallback"><UserRound /></span>
            <div>
              <strong>{{ account.profile?.nickname }}</strong>
              <div><BadgeCheck />邮箱已验证</div>
            </div>
          </div>
          <div v-else class="field">
            <label for="email">QQ 邮箱</label>
            <div class="control">
              <Mail /><input
                id="email"
                v-model="email"
                type="email"
                placeholder="请输入数字 QQ 邮箱"
                autocomplete="username"
                required
                maxlength="71"
                :disabled="busy || sending"
              />
            </div>
          </div>
          <div v-if="register || reset" class="field">
            <label for="code">邮箱验证码</label>
            <div class="control">
              <KeyRound /><input
                id="code"
                v-model="code"
                placeholder="6 位数字"
                maxlength="6"
                inputmode="numeric"
                autocomplete="one-time-code"
                required
              />
              <button
                type="button"
                class="send"
                :disabled="sending || busy || remaining > 0"
                @click="send"
              >
                {{ remaining ? remaining + ' 秒后重发' : sending ? '发送中…' : '发送验证码' }}
              </button>
            </div>
          </div>
          <div v-if="member || register" class="field">
            <label for="nickname">昵称</label>
            <div class="control">
              <UserRound /><input
                id="nickname"
                v-model="nickname"
                autocomplete="nickname"
                placeholder="在协会里怎么称呼你"
                required
                maxlength="24"
              />
            </div>
          </div>
          <div v-if="!member" class="field">
            <div class="field-row">
              <label for="password">{{ reset ? '新密码' : '密码' }}</label><RouterLink
                v-if="login"
                to="/reset"
                >忘记密码？</RouterLink
              >
            </div>
            <div class="control">
              <LockKeyhole /><input
                id="password"
                v-model="password"
                :type="showPassword ? 'text' : 'password'"
                :placeholder="login ? '请输入密码' : '12 至 128 个字符'"
                :autocomplete="login ? 'current-password' : 'new-password'"
                required
              />
              <button
                type="button"
                :aria-label="showPassword ? '隐藏密码' : '显示密码'"
                @click="showPassword = !showPassword"
              >
                <EyeOff v-if="showPassword" /><Eye v-else />
              </button>
            </div>
          </div>
          <div v-if="member || register" class="choice">
            <input id="consent" v-model="consent" type="checkbox" />
            <label for="consent"
              >允许使用 QQ 头像<span
                >服务器将向 QQ 获取并缓存头像。可随时撤回，未授权或获取失败时使用默认头像。</span
              ></label
            >
          </div>
          <p v-if="problem" class="notice bad" role="alert">{{ problem }}</p>
          <p v-else-if="message" class="notice" role="status">{{ message }}</p>
          <Button
            type="submit"
            class="primary-action"
            :disabled="busy || sending || (member && unchanged)"
            ><LoaderCircle v-if="busy" class="motion-safe:animate-spin" />{{
              busy ? '处理中…' : label
            }}<ArrowRight v-if="!busy && !member"
          /></Button>
          <button v-if="member" class="exit" type="button" :disabled="busy" @click="logout">
            <LogOut />退出登录
          </button>
          <p v-if="login" class="switch">
            还没有账号？<RouterLink to="/register">注册账号</RouterLink>
          </p>
        </form>
        <div v-else>
          <p role="alert" class="notice bad">{{ problem }}</p>
          <button class="back" @click="sync()">重新加载</button>
        </div>
      </div>
      <RouterLink class="status-link" to="/dev"><Activity />服务状态</RouterLink>
    </div>
  </main>
</template>
