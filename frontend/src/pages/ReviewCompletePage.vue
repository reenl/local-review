<script setup lang="ts">
import { RouterLink } from 'vue-router';
import { JudgmentKind } from '../gen/review.v1';

defineProps<{ judgment: JudgmentKind | null }>();
</script>

<template>
  <section class="completion" role="status">
    <template v-if="judgment === JudgmentKind.APPROVE">
      <p class="eyebrow">APPROVE</p>
      <h2>Review approved</h2>
      <p>Head is accepted. Any Review comments are follow-up work.</p>
      <p>Return to your agent. The terminal reports whether Head was pushed to origin.</p>
    </template>
    <template v-else-if="judgment === JudgmentKind.FIX_REVIEW_COMMENTS">
      <p class="eyebrow">FIX REVIEW COMMENTS</p>
      <h2>Review sent to your agent</h2>
      <p>Your Review comments are on stdout. You can close this tab and return to your agent.</p>
    </template>
    <template v-else>
      <h2>No Review has been submitted</h2>
      <RouterLink :to="{ name: 'review' }">Return to the Review</RouterLink>
    </template>
  </section>
</template>
