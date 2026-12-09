<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue';

const props = defineProps<{
  png: Uint8Array;
  path: string;
  side: 'Base' | 'Head';
  showSide: boolean;
}>();
const source = ref('');
const failed = ref(false);

watch(
  () => props.png,
  (png) => {
    if (source.value) URL.revokeObjectURL(source.value);
    source.value = png.length
      ? URL.createObjectURL(new Blob([Uint8Array.from(png)], { type: 'image/png' }))
      : '';
    failed.value = false;
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  if (source.value) URL.revokeObjectURL(source.value);
});
</script>

<template>
  <figure class="image-preview">
    <figcaption v-if="showSide">{{ side }}</figcaption>
    <p v-if="failed || !png.length" class="no-hunks">Image preview unavailable.</p>
    <a
      v-else
      :href="source"
      target="_blank"
      rel="noopener"
      :aria-label="`Open ${side} image: ${path}`"
    >
      <img :src="source" :alt="`${side}: ${path}`" @error="failed = true" />
    </a>
  </figure>
</template>

<style scoped>
.image-preview {
  min-width: 0;
  margin: 0;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
}
figcaption {
  padding: 0.6rem 0.8rem;
  color: var(--muted);
  background: var(--surface-raised);
  border-bottom: 1px solid var(--border);
}
a {
  display: grid;
  place-items: center;
  padding: 1rem;
  background-color: var(--surface);
  background-image: repeating-conic-gradient(var(--border) 0% 25%, transparent 0% 50%);
  background-size: 16px 16px;
}
img {
  display: block;
  max-width: 100%;
  max-height: 28rem;
  object-fit: contain;
}
</style>
