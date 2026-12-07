<script setup lang="ts">
import { RouterView } from 'vue-router';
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
    <RouterView />
  </main>
</template>
