<script setup lang="ts">
import { ref } from 'vue';
import { RouterView, useRouter } from 'vue-router';
import type { JudgmentKind } from './gen/review.v1';

const router = useRouter();
const judgment = ref<JudgmentKind | null>(null);

function complete(kind: JudgmentKind): void {
  judgment.value = kind;
  void router.push({ name: 'review-complete' });
}
</script>

<template>
  <main class="review">
    <header class="topbar">
      <div>
        <p class="eyebrow">LOCAL REVIEW</p>
        <h1>Review the change.</h1>
      </div>
      <span class="local-badge">Local · Offline</span>
    </header>
    <RouterView v-slot="{ Component, route }">
      <component
        :is="Component"
        v-bind="route.name === 'review-complete' ? { judgment } : {}"
        @complete="complete"
      />
    </RouterView>
  </main>
</template>
