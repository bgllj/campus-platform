import { createRouter, createWebHistory } from 'vue-router'
const account = () => import('./pages/AccountPage.vue')
const section = () => import('./pages/SectionPage.vue')
export const router = createRouter({
  history: createWebHistory(),
  scrollBehavior(to, from, saved) {
    if (saved) return saved
    if (to.path !== from.path) return { top: 0 }
  },
  routes: [
    {
      path: '/',
      name: 'home',
      component: () => import('./pages/HomePage.vue'),
      meta: { title: '首页' },
    },
    {
      path: '/activities/:id([a-fA-F0-9-]{36})',
      name: 'activity',
      component: () => import('./pages/ActivityPage.vue'),
      meta: { title: '活动详情' },
    },
    {
      path: '/admin/club',
      name: 'admin-club',
      component: () => import('./pages/ClubAdmin.vue'),
      meta: { title: '协会管理', member: true, admin: true },
    },
    { path: '/teams', name: 'teams', component: section, meta: { title: '找队友' } },
    { path: '/tools', name: 'tools', component: section, meta: { title: '找工具' } },
    {
      path: '/messages',
      name: 'messages',
      component: section,
      meta: { title: '队伍群聊', member: true },
    },
    {
      path: '/notifications',
      name: 'notifications',
      component: section,
      meta: { title: '通知', member: true },
    },
    {
      path: '/me',
      name: 'me',
      component: () => import('./pages/ProfilePage.vue'),
      meta: { title: '个人资料', member: true },
    },
    {
      path: '/dev',
      name: 'dev',
      component: () => import('./pages/EnvironmentCheck.vue'),
      meta: { title: '服务状态' },
    },
    { path: '/login', name: 'login', component: account, meta: { title: '登录', auth: true } },
    {
      path: '/register',
      name: 'register',
      component: account,
      meta: { title: '创建账号', auth: true },
    },
    { path: '/reset', name: 'reset', component: account, meta: { title: '找回密码', auth: true } },
    {
      path: '/:pathMatch(.*)*',
      name: 'missing',
      component: section,
      meta: { title: '页面不存在' },
    },
  ],
})
