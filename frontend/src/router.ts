import { createRouter, createWebHistory } from 'vue-router';
import type { RouterHistory } from 'vue-router';
import ReviewPage from './pages/ReviewPage.vue';

export function createReviewRouter(history: RouterHistory = createWebHistory()) {
  return createRouter({
    history,
    routes: [{ path: '/', name: 'review', component: ReviewPage }],
  });
}
