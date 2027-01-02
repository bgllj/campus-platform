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
    {
      path: '/teams',
      name: 'teams',
      component: () => import('./pages/TeamsPage.vue'),
      meta: { title: '找队友' },
    },
    {
      path: '/teams/carpool',
      name: 'carpool',
      component: () => import('./pages/CarpoolPage.vue'),
      meta: { title: '校园拼车' },
    },
    {
      path: '/teams/carpool/new',
      name: 'carpool-new',
      component: () => import('./pages/RideEditor.vue'),
      meta: { title: '发布拼车', member: true },
    },
    {
      path: '/admin/team-modules',
      name: 'team-modules',
      component: () => import('./pages/ModuleAdmin.vue'),
      props: { kind: 'team' },
      meta: { title: '组队模块管理', member: true, admin: true },
    },
    {
      path: '/teams/new',
      name: 'new-team',
      component: () => import('./pages/TeamEditor.vue'),
      meta: { title: '发起招募', member: true },
    },
    {
      path: '/teams/:id([a-fA-F0-9-]{36})',
      name: 'team',
      component: () => import('./pages/TeamDetail.vue'),
      meta: { title: '招募详情' },
    },
    {
      path: '/teams/:id([a-fA-F0-9-]{36})/edit',
      name: 'team-edit',
      component: () => import('./pages/TeamEditor.vue'),
      meta: { title: '编辑招募', member: true },
    },
    {
      path: '/me/teams',
      name: 'mine',
      component: () => import('./pages/TeamsPage.vue'),
      meta: { title: '我的队伍', member: true },
    },
    {
      path: '/me/applications',
      name: 'applications',
      component: () => import('./pages/TeamInbox.vue'),
      meta: { title: '我的申请', member: true },
    },
    {
      path: '/me/reports',
      name: 'reports',
      component: () => import('./pages/FeedbackPage.vue'),
      meta: { title: '我的举报', member: true },
    },
    {
      path: '/admin/reports',
      name: 'governance',
      component: () => import('./pages/GovernancePage.vue'),
      meta: { title: '反馈与治理', member: true, admin: true },
    },
    {
      path: '/admin/users',
      name: 'user-roles',
      component: () => import('./pages/RoleAdmin.vue'),
      meta: { title: '用户与权限', member: true, admin: true, superOnly: true },
    },
    {
      path: '/admin/teams',
      name: 'team-review',
      component: () => import('./pages/TeamReview.vue'),
      meta: { title: '组队审核', member: true, admin: true },
    },
    {
      path: '/tools',
      name: 'tools',
      component: () => import('./pages/ToolsPage.vue'),
      meta: { title: '找工具' },
    },
    {
      path: '/tools/:id([a-fA-F0-9-]{36})',
      name: 'tool',
      component: () => import('./pages/ToolDetail.vue'),
      meta: { title: '工具详情' },
    },
    {
      path: '/tools/new',
      name: 'tool-new',
      component: () => import('./pages/ToolInbox.vue'),
      meta: { title: '推荐工具', member: true },
    },
    {
      path: '/me/tool-submissions',
      name: 'submissions',
      component: () => import('./pages/ToolInbox.vue'),
      meta: { title: '我的投稿', member: true },
    },
    {
      path: '/me/tool-feedback',
      name: 'tool-feedback',
      component: () => import('./pages/ToolInbox.vue'),
      meta: { title: '我的反馈', member: true },
    },
    {
      path: '/admin/tool-modules',
      name: 'tool-modules',
      component: () => import('./pages/ModuleAdmin.vue'),
      props: { kind: 'tool' },
      meta: { title: '工具模块管理', member: true, admin: true },
    },
    {
      path: '/admin/tools',
      name: 'tool-admin',
      component: () => import('./pages/ToolAdmin.vue'),
      meta: { title: '工具管理', member: true, admin: true },
    },
    {
      path: '/messages/:id([a-fA-F0-9-]{36})?',
      name: 'messages',
      component: () => import('./pages/MessagesPage.vue'),
      meta: { title: '队伍群聊', member: true },
    },
    {
      path: '/notifications',
      name: 'notifications',
      component: () => import('./pages/TeamInbox.vue'),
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
