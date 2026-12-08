<script setup lang="ts">
import { computed, inject, ref, useId, watch } from 'vue';
import type { ReviewThread } from '../gen/review.v1';
import { reviewThreadControls } from '../reviewThreads';

const props = defineProps<{
  thread?: ReviewThread;
  body: string;
  heading: string;
  quote?: string;
  outdated?: boolean;
}>();
const controls = inject(reviewThreadControls, null);
const locallyCollapsed = ref(false);
const replyInputId = useId();
const collapsed = computed(() =>
  controls && props.thread ? controls.collapsed.has(props.thread.id) : locallyCollapsed.value,
);
const draft = computed({
  get: () => (props.thread ? (controls?.drafts.get(props.thread.id) ?? '') : ''),
  set: (value: string) => {
    if (props.thread && controls) controls.drafts.set(props.thread.id, value);
  },
});
const failure = computed(() => (props.thread ? controls?.errors.get(props.thread.id) : undefined));
const readOnly = computed(() => controls?.readOnly.value ?? true);
const disabled = computed(() => controls?.disabled.value ?? true);

function toggle(): void {
  if (controls && props.thread) {
    if (collapsed.value) controls.collapsed.delete(props.thread.id);
    else controls.collapsed.add(props.thread.id);
  } else locallyCollapsed.value = !locallyCollapsed.value;
}

watch(
  () => props.thread?.resolved,
  (resolved) => {
    if (resolved && controls && props.thread) controls.collapsed.add(props.thread.id);
  },
  { immediate: true },
);
</script>

<template>
  <article class="review-thread" :class="{ 'resolved-thread': thread?.resolved }">
    <button type="button" class="thread-header" :aria-expanded="!collapsed" @click="toggle">
      <svg
        viewBox="0 0 12 12"
        fill="none"
        stroke="currentColor"
        aria-hidden="true"
        :class="{ collapsed }"
      >
        <path d="m3 4.5 3 3 3-3" />
      </svg>
      <span class="thread-title">{{ heading }}</span>
      <span v-if="thread?.resolved" class="resolved-label">Resolved</span>
      <span v-if="outdated" class="outdated-label">Outdated</span>
    </button>
    <div :id="`${replyInputId}-content`" v-show="!collapsed" class="thread-content">
      <blockquote v-if="quote !== undefined" class="quoted-code">{{ quote }}</blockquote>
      <div class="thread-message">
        <p class="thread-author">
          <span class="user-avatar" aria-hidden="true">U</span>{{ thread?.author || 'User' }}
        </p>
        <p class="line-comment-body">{{ body }}</p>
      </div>
      <div
        v-for="(reply, index) in thread?.replies ?? []"
        :key="index"
        class="thread-message thread-reply"
      >
        <p class="thread-author">
          <span class="user-avatar" aria-hidden="true">U</span>{{ reply.author }}
        </p>
        <p class="line-comment-body">{{ reply.body }}</p>
      </div>
      <p v-if="failure" class="thread-failure" role="alert">{{ failure }}</p>
      <form
        v-if="!readOnly && thread && !thread.resolved"
        class="thread-reply-form"
        @submit.prevent="controls?.reply(thread.id)"
      >
        <label :for="replyInputId" class="visually-hidden">Write a reply</label>
        <textarea
          :id="replyInputId"
          v-model="draft"
          aria-label="Write a reply"
          rows="2"
          placeholder="Write a reply…"
          :disabled="disabled"
        />
        <button type="submit" class="secondary" :disabled="disabled || draft.trim() === ''">
          Reply
        </button>
      </form>
      <div v-if="!readOnly && thread" class="thread-actions">
        <button
          type="button"
          class="secondary"
          :data-action="thread.resolved ? 'reopen-thread' : 'resolve-thread'"
          :disabled="disabled"
          @click="controls?.resolve(thread.id, !thread.resolved)"
        >
          {{ thread.resolved ? 'Reopen' : 'Resolve comment' }}
        </button>
      </div>
    </div>
  </article>
</template>

<style>
.review-thread {
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  overflow: hidden;
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  font-size: 0.8rem;
}
.split-cell .review-thread.line-comment,
.review-thread.line-comment {
  padding: 0;
}
.thread-header {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  width: 100%;
  padding: 0.6rem 0.75rem;
  border-radius: 0;
  background: var(--surface-raised);
  color: var(--muted);
  font-size: 0.7rem;
  font-weight: 400;
  text-align: left;
}
.thread-header svg {
  width: 0.75rem;
  height: 0.75rem;
  flex: none;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.thread-header svg.collapsed {
  transform: rotate(-90deg);
}
.thread-title {
  flex: 1;
  min-width: 0;
}
.thread-header .outdated-label {
  margin: 0;
}
.resolved-label {
  color: var(--accent);
  font-size: 0.65rem;
}
.thread-content {
  border-top: 1px solid var(--border);
}
.thread-content > .quoted-code {
  margin: 0.75rem;
}
.thread-message {
  padding: 0.75rem;
}
.thread-reply {
  border-top: 1px solid var(--border);
}
.thread-author {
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
  flex: none;
  width: 1.3rem;
  height: 1.3rem;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 0.65rem;
}
.thread-message .line-comment-body {
  margin: 0;
}
.thread-reply-form {
  display: grid;
  gap: 0.5rem;
  padding: 0.75rem;
  border-top: 1px solid var(--border);
}
.thread-reply-form textarea {
  width: 100%;
  min-height: 3rem;
  resize: vertical;
  font-size: 0.8rem;
}
.thread-reply-form button {
  justify-self: end;
}
.thread-actions {
  padding: 0.6rem 0.75rem;
  border-top: 1px solid var(--border);
  background: var(--surface-raised);
}
.thread-actions button,
.thread-reply-form button {
  padding: 0.4rem 0.65rem;
  font-size: 0.75rem;
}
.thread-failure {
  margin: 0.75rem;
  color: var(--text);
  background: var(--warning);
  padding: 0.5rem;
}
</style>
