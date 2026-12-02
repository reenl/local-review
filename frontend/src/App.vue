<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { fetchDiffVersion } from './api/diffVersion';
import DiffVersionView from './components/DiffVersionView.vue';
import type { DiffVersion } from './gen/review.v1';
import { openReviewSocket } from './reviewSocket';

const failure = ref<string | null>(null);
const offeredNumber = ref<number | null>(null);
const version = ref<DiffVersion | null>(null);

onMounted(async () => {
  try {
    version.value = await fetchDiffVersion('latest');
    openReviewSocket((offer) => {
      offeredNumber.value = offer.number;
    });
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  }
});
</script>

<template>
  <main class="review">
    <p v-if="failure !== null" class="failure">{{ failure }}</p>
    <p v-if="offeredNumber !== null" class="offer">
      A newer Diff version exists: {{ offeredNumber }}.
    </p>
    <DiffVersionView v-if="version !== null" :version="version" />
  </main>
</template>
