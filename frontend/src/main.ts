import { createApp } from 'vue';
import App from './App.vue';
import { createReviewRouter } from './router';
import './styles/layout.css';

createApp(App).use(createReviewRouter()).mount('#review');
