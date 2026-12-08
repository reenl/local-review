<script setup lang="ts">
defineProps<{
  heading: string;
  body: string;
  quote?: string;
  outdated?: boolean;
}>();
</script>

<template>
  <details class="review-comment-card" open>
    <summary class="comment-header">
      <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" aria-hidden="true">
        <path d="m3 4.5 3 3 3-3" />
      </svg>
      <span class="comment-title">{{ heading }}</span>
      <span v-if="outdated" class="outdated-label">Outdated</span>
    </summary>
    <div class="comment-content">
      <blockquote v-if="quote !== undefined" class="quoted-code">{{ quote }}</blockquote>
      <p class="comment-author"><span class="user-avatar" aria-hidden="true">U</span>User</p>
      <p class="line-comment-body">{{ body }}</p>
    </div>
  </details>
</template>

<style>
.review-comment-card {
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  overflow: hidden;
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  font-size: 0.8rem;
}
.split-cell .review-comment-card.line-comment,
.review-comment-card.line-comment {
  padding: 0;
}
.comment-header {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.6rem 0.75rem;
  list-style: none;
  cursor: pointer;
  background: var(--surface-raised);
  color: var(--muted);
  font-size: 0.7rem;
}
.comment-header::-webkit-details-marker {
  display: none;
}
.comment-header svg {
  width: 0.75rem;
  height: 0.75rem;
  flex: none;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.review-comment-card:not([open]) .comment-header svg {
  transform: rotate(-90deg);
}
.comment-title {
  flex: 1;
  min-width: 0;
}
.comment-header .outdated-label {
  margin: 0;
}
.comment-content {
  border-top: 1px solid var(--border);
  padding: 0.75rem;
}
.comment-content > .quoted-code {
  margin: 0 0 0.75rem;
}
.comment-author {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin: 0 0 0.6rem;
  font-size: 0.75rem;
  font-weight: 600;
}
.user-avatar {
  display: grid;
  place-items: center;
  width: 1.3rem;
  height: 1.3rem;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 0.65rem;
}
.comment-content .line-comment-body {
  margin: 0;
}
</style>
