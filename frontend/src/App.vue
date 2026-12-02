<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { fetchDiffVersion } from './api/diffVersion';
import DiffVersionView from './components/DiffVersionView.vue';
import type { DiffVersion, DiffVersionOffer } from './gen/review.v1';
import { openReviewSocket } from './reviewSocket';

const failure = ref<string | null>(null);
const offer = ref<DiffVersionOffer | null>(null);
const version = ref<DiffVersion | null>(null);

onMounted(async () => {
  try {
    version.value = await fetchDiffVersion('latest');
    openReviewSocket(async (incoming: DiffVersionOffer) => {
      const shown = version.value;
      if (shown === null || incoming.number <= shown.number) {
        return;
      }
      offer.value = incoming;
      version.value = await fetchDiffVersion(String(incoming.number));
    });
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  }
});
</script>

<template>
  <main class="review">
    <p v-if="failure !== null" class="failure">{{ failure }}</p>
    <p v-if="offer !== null" class="offer">
      The Review session moved to Diff version {{ offer.number }}.
    </p>
    <DiffVersionView v-if="version !== null" :version="version" />
  </main>
</template>
