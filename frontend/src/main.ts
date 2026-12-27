import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { createRouter, createWebHistory, RouterView } from 'vue-router'
import './styles.css'

const router = createRouter({
  history: createWebHistory(),
  routes: [{ path: '/', component: () => import('./pages/EnvironmentCheck.vue') }],
})
createApp(RouterView).use(createPinia()).use(router).mount('#app')
