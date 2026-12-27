import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { createRouter, createWebHistory, RouterView } from 'vue-router'
import './styles.css'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/dev', component: () => import('./pages/EnvironmentCheck.vue') },
    {
      path: '/login',
      alias: '/',
      name: 'login',
      component: () => import('./pages/AccountPage.vue'),
    },
    { path: '/register', name: 'register', component: () => import('./pages/AccountPage.vue') },
    { path: '/reset', name: 'reset', component: () => import('./pages/AccountPage.vue') },
    { path: '/me', name: 'me', component: () => import('./pages/AccountPage.vue') },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
})
createApp(RouterView).use(createPinia()).use(router).mount('#app')
