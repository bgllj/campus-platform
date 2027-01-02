<script setup lang="ts">
import { ref, computed } from 'vue'
import { useRouter } from 'vue-router'
import { BadgeCheck, LogOut, UserRound } from '@lucide/vue'
import AccountAvatar from '@/components/AccountAvatar.vue'
import AvatarChoice from '@/components/AvatarChoice.vue'
import FormField from '@/components/ui/FormField.vue'
import FeedbackNote from '@/components/ui/FeedbackNote.vue'
import { Button } from '@/components/ui/button'
import { useAccount, nicknameValid } from '@/lib/account'
import { ApiFailure, readData, explain } from '@/lib/api'

const router = useRouter()
const account = useAccount()
const nickname = ref(account.profile?.nickname ?? '')
const consent = ref(!!account.profile?.avatar_consent)
const busy = ref(false)
const problem = ref('')
const invalid = ref('')
const message = ref('')
const unchanged = computed(
  () =>
    account.profile?.nickname === nickname.value.trim() &&
    account.profile.avatar_consent === consent.value,
)
function resetFeedback() {
  message.value = ''
  invalid.value = ''
  problem.value = ''
}
async function leave(note: string) {
  account.clear()
  account.note = note
  account.announceChange()
  await router.replace('/login')
}
async function act(action: 'save' | 'logout') {
  if (busy.value || !account.profile) return
  resetFeedback()
  if (action === 'save' && !nicknameValid(nickname.value)) {
    invalid.value = '昵称需为 1 至 24 个字符，请使用文字、少量数字或连接符，避免联系方式。'
    document.getElementById('nickname')?.focus()
    return
  }
  busy.value = true
  try {
    if (action === 'logout') {
      await readData('/api/v1/auth/logout', {
        method: 'POST',
        body: {},
        csrf: account.profile.csrf_token,
      })
      await leave('已安全退出。')
    } else {
      await account.save(nickname.value.trim(), consent.value)
      nickname.value = account.profile?.nickname ?? ''
      message.value = '个人资料已保存。'
      account.announceChange()
    }
  } catch (error) {
    if (error instanceof ApiFailure && error.status === 401) await leave('登录已失效，请重新登录。')
    else problem.value = explain(error, 'me')
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <div class="wrap page-section profile-layout">
    <div>
      <h1>个人资料</h1>
      <details class="mt-3 text-sm text-muted">
        <summary class="cursor-pointer text-action">查看我的账号编号</summary>
        <code class="block mt-2 wrap-anywhere select-all">{{ account.profile?.id }}</code>
        <p class="mt-1">用于核对管理员任命。请勿发送密码或验证码。</p>
      </details>
      <p class="mt-3 text-muted">管理你的昵称与头像授权。</p>
      <div class="mt-4 flex flex-wrap gap-3 text-action">
        <RouterLink to="/me/teams" class="inline-flex min-h-11 items-center">我的队伍</RouterLink>
        <RouterLink to="/me/applications" class="inline-flex min-h-11 items-center"
          >我的申请</RouterLink
        >
        <RouterLink to="/me/tool-submissions" class="inline-flex min-h-11 items-center"
          >我的投稿</RouterLink
        >
        <RouterLink to="/me/tool-feedback" class="inline-flex min-h-11 items-center"
          >我的反馈</RouterLink
        >
        <RouterLink to="/me/reports" class="inline-flex min-h-11 items-center">我的举报</RouterLink>
      </div>
      <Button v-if="account.isSuper" class="mt-5 mr-2" as-child
        ><RouterLink to="/admin/users">用户与权限</RouterLink></Button
      >
      <Button v-if="account.isAdmin" as-child class="mt-5 mr-2"
        ><RouterLink to="/admin/reports">反馈与治理</RouterLink></Button
      >
      <Button v-if="account.isAdmin" variant="outline" as-child class="mt-5 mr-2"
        ><RouterLink to="/admin/tools">工具管理</RouterLink></Button
      >
      <Button v-if="account.isAdmin" variant="outline" as-child class="mt-5 mr-2"
        ><RouterLink to="/admin/tool-modules">工具模块管理</RouterLink></Button
      >
      <Button v-if="account.isAdmin" variant="outline" as-child class="mt-5 mr-2"
        ><RouterLink to="/admin/team-modules">组队模块管理</RouterLink></Button
      >
      <Button v-if="account.isAdmin" variant="outline" as-child class="mt-5 mr-2"
        ><RouterLink to="/admin/teams">组队审核</RouterLink></Button
      >
      <Button v-if="account.isAdmin" variant="outline" as-child class="mt-5"
        ><RouterLink to="/admin/club">协会管理</RouterLink></Button
      >
    </div>
    <form
      class="sheet grid min-w-0 gap-6 p-5 sm:p-8"
      novalidate
      @submit.prevent="act('save')"
      @input="resetFeedback"
    >
      <div class="flex items-center gap-4 border-b border-line pb-6">
        <AccountAvatar class="size-16" :src="consent ? account.profile?.avatar_path : null" />
        <div class="min-w-0">
          <strong class="text-xl wrap-anywhere">{{ account.profile?.nickname }}</strong>
          <span v-if="account.isAdmin" class="ml-2 badge">{{
            account.isSuper ? '超级管理员' : '管理员'
          }}</span>
          <div class="mt-1 flex items-center gap-1 text-sm text-success">
            <BadgeCheck class="size-4" aria-hidden="true" />邮箱已验证
          </div>
        </div>
      </div>
      <FormField
        id="nickname"
        v-model="nickname"
        label="昵称"
        :icon="UserRound"
        :error="invalid"
        autocomplete="nickname"
        required
        maxlength="24"
        placeholder="在协会里怎么称呼你"
        :disabled="busy"
      />
      <AvatarChoice v-model="consent" :disabled="busy" />
      <FeedbackNote :problem="problem" :message="message" />
      <div class="flex flex-wrap items-center justify-between gap-2">
        <Button type="submit" :disabled="busy || unchanged">保存修改</Button>
        <Button variant="ghost" type="button" :disabled="busy" @click="act('logout')"
          ><LogOut aria-hidden="true" />退出登录</Button
        >
      </div>
    </form>
  </div>
</template>
<style scoped>
.profile-layout {
  display: grid;
  gap: 28px;
  max-width: 920px;
}
@media (min-width: 768px) {
  .profile-layout {
    grid-template-columns: 1fr 1.9fr;
  }
}
@media (max-width: 639px) {
  .profile-layout {
    gap: 12px;
    padding-block: 16px;
  }
  .profile-layout h1 {
    font-size: 25px;
  }
  .profile-layout form {
    padding: 16px;
    gap: 15px;
  }
  .profile-layout form > div:first-child {
    padding-bottom: 14px;
  }
  .profile-layout .mt-4 {
    margin-top: 4px;
  }
}
</style>
