<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, nextTick, ref } from 'vue';
import { fetchDiffVersion } from '../api/diffVersion';
import {
  fetchReviewComments,
  writeLineComment,
  writeGenericComment,
  takeJudgment,
} from '../api/reviewComments';
import DiffVersionView from '../components/DiffVersionView.vue';
import { JudgmentKind, Side } from '../gen/review.v1';
import type {
  Anchor,
  DiffVersion,
  DiffVersionOffer,
  GenericComment,
  LineComment,
} from '../gen/review.v1';
import { openReviewSocket } from '../reviewSocket';

const failure = ref<string | null>(null);
const offer = ref<DiffVersionOffer | null>(null);
const version = ref<DiffVersion | null>(null);
const captured = ref<LineComment[]>([]);
const genericComments = ref<GenericComment[]>([]);
const genericDraft = ref('');
const reviewCommentCount = computed(() => captured.value.length + genericComments.value.length);
const anchor = ref<Anchor | null>(null);
const draft = ref('');
const hasDraft = computed(() => draft.value.trim() !== '' || genericDraft.value.trim() !== '');
const busy = ref(false);
const judgment = ref<JudgmentKind | null>(null);
const finished = computed(() => judgment.value !== null);
const editor = ref<HTMLTextAreaElement | null>(null);
const reviewPopover = ref<HTMLElement | null>(null);
const reviewOpen = ref(false);
const treeCollapsed = ref(false);
let socket: WebSocket | null = null;
let reconnect: ReturnType<typeof setTimeout> | null = null;
let unmounted = false;

function updateReviewOpen(event: Event): void {
  reviewOpen.value = (event as ToggleEvent).newState === 'open';
}

function connect(): void {
  if (finished.value || unmounted) return;
  socket = openReviewSocket((incoming: DiffVersionOffer) => {
    const shown = version.value;
    if (shown !== null && incoming.number > shown.number) offer.value = incoming;
  });
  socket.addEventListener('close', () => {
    if (!finished.value && !unmounted) reconnect = setTimeout(connect, 500);
  });
}

function selectLine(selected: Anchor): void {
  if (finished.value || busy.value || (anchor.value !== null && draft.value.trim() !== '')) return;
  anchor.value = selected;
  draft.value = '';
  failure.value = null;
  void nextTick(() => editor.value?.focus());
}

async function captureDraft(): Promise<void> {
  if (anchor.value === null || version.value === null) return;
  const saved = await writeLineComment({
    diff_version: version.value.number,
    anchor: anchor.value,
    body: draft.value,
  });
  captured.value.push(saved);
  anchor.value = null;
  draft.value = '';
}

async function saveLineComment(): Promise<void> {
  if (finished.value || busy.value || draft.value.trim() === '') return;
  busy.value = true;
  failure.value = null;
  try {
    await captureDraft();
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  } finally {
    busy.value = false;
  }
}

async function captureGenericDraft(): Promise<void> {
  if (genericDraft.value.trim() === '') return;
  const saved = await writeGenericComment({ body: genericDraft.value });
  genericComments.value.push(saved);
  genericDraft.value = '';
}

async function saveGenericComment(): Promise<void> {
  if (finished.value || busy.value || genericDraft.value.trim() === '') return;
  busy.value = true;
  failure.value = null;
  try {
    await captureGenericDraft();
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  } finally {
    busy.value = false;
  }
}

async function finish(kind: JudgmentKind): Promise<void> {
  if (finished.value || busy.value) return;
  if (
    kind === JudgmentKind.FIX_REVIEW_COMMENTS &&
    reviewCommentCount.value === 0 &&
    !hasDraft.value
  )
    return;
  busy.value = true;
  failure.value = null;
  try {
    if (anchor.value !== null && draft.value.trim() !== '') await captureDraft();
    await captureGenericDraft();
    await takeJudgment(kind);
    judgment.value = kind;
    if (reconnect !== null) clearTimeout(reconnect);
    socket?.close(1000);
    anchor.value = null;
    draft.value = '';
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  } finally {
    busy.value = false;
  }
}

function protectDraft(event: BeforeUnloadEvent): void {
  if (hasDraft.value && !finished.value) event.preventDefault();
}

onMounted(async () => {
  window.addEventListener('beforeunload', protectDraft);
  try {
    version.value = await fetchDiffVersion('latest');
    const saved = await fetchReviewComments();
    captured.value = saved.line_comments;
    genericComments.value = saved.generic_comments;
    connect();
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  }
});
onBeforeUnmount(() => {
  unmounted = true;
  if (reconnect !== null) clearTimeout(reconnect);
  socket?.close(1000);
  window.removeEventListener('beforeunload', protectDraft);
});
</script>

<template>
  <header class="topbar">
    <button
      type="button"
      class="tree-toggle secondary"
      aria-controls="file-tree"
      :aria-expanded="!treeCollapsed"
      :aria-label="treeCollapsed ? 'Show file tree' : 'Hide file tree'"
      :title="treeCollapsed ? 'Show file tree' : 'Hide file tree'"
      @click="treeCollapsed = !treeCollapsed"
    >
      <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" aria-hidden="true">
        <rect x="2" y="3" width="16" height="14" rx="2" />
        <path d="M7 3v14" />
      </svg>
    </button>
    <h1>Local Review</h1>
    <div v-if="version !== null" class="review-pair">
      <span
        >Base <code :title="version.base_oid">{{ version.base_oid.slice(0, 10) }}</code></span
      >
      <span aria-hidden="true">→</span>
      <span
        >Head <code :title="version.head_oid">{{ version.head_oid.slice(0, 10) }}</code></span
      >
      <span class="version-number">Diff version {{ version.number }}</span>
    </div>
    <button
      type="button"
      class="review-toggle"
      aria-haspopup="dialog"
      aria-controls="review-panel"
      popovertarget="review-panel"
      :aria-expanded="reviewOpen"
      :disabled="version === null"
    >
      Review <span v-if="reviewCommentCount > 0" class="count">{{ reviewCommentCount }}</span>
      <span aria-hidden="true">▾</span>
    </button>
  </header>
  <p v-if="failure !== null && !reviewOpen" class="failure" role="alert">{{ failure }}</p>
  <p v-if="offer !== null && !finished" class="offer">
    A newer Diff version is available: {{ offer.number }}.
  </p>
  <div v-if="version !== null" class="workspace">
    <div class="diff-panel">
      <p class="diff-rule">
        Changes from the merge base to Head.
        <template v-if="!finished">Select a line number to write a Line comment.</template>
      </p>
      <DiffVersionView
        :version="version"
        :line-comments="captured"
        :selected-anchor="anchor"
        :disabled="finished || busy || anchor !== null"
        :tree-collapsed="treeCollapsed"
        @select-line="selectLine"
      >
        <template #editor>
          <form v-if="anchor !== null" @submit.prevent="saveLineComment">
            <p class="anchor-position">
              {{ anchor.side === Side.BASE ? 'Base' : 'Head' }} line {{ anchor.start_line }}
            </p>
            <label for="line-comment">What needs to change?</label>
            <textarea
              id="line-comment"
              ref="editor"
              v-model="draft"
              :disabled="busy"
              rows="4"
              placeholder="Describe the change you want…"
            />
            <div class="editor-actions">
              <button
                type="button"
                class="secondary"
                :disabled="busy"
                @click="
                  anchor = null;
                  draft = '';
                "
              >
                Cancel
              </button>
              <button type="submit" :disabled="busy || draft.trim() === ''">
                {{ busy ? 'Saving…' : 'Save Line comment' }}
              </button>
            </div>
          </form>
        </template>
      </DiffVersionView>
    </div>
  </div>
  <p v-else-if="failure === null" class="loading">Opening your diff…</p>
  <section
    id="review-panel"
    ref="reviewPopover"
    class="feedback-panel"
    popover="auto"
    role="dialog"
    aria-labelledby="review-title"
    @beforetoggle="updateReviewOpen"
  >
    <div class="feedback-heading">
      <h2 id="review-title">
        Your review <span class="count">{{ reviewCommentCount }}</span>
      </h2>
      <button
        type="button"
        class="close-review secondary"
        aria-label="Close review"
        autofocus
        @click="reviewPopover?.hidePopover()"
      >
        ✕
      </button>
    </div>
    <p v-if="failure !== null" class="failure" role="alert">{{ failure }}</p>
    <div v-if="finished" class="review-outcome" role="status">
      <template v-if="judgment === JudgmentKind.APPROVE">
        <h3>Review approved</h3>
        <p>Any Review comments are follow-up work. The terminal reports the push result.</p>
      </template>
      <template v-else>
        <h3>Fix review comments requested</h3>
        <p>Your Review comments have been sent to your agent.</p>
      </template>
    </div>
    <p v-if="captured.length === 0 && !finished" class="empty-feedback">
      Use a line number for feedback on code, or write a Generic comment below.
    </p>
    <p v-else-if="captured.length > 0" class="empty-feedback">
      {{ captured.length }} saved {{ captured.length === 1 ? 'Line comment' : 'Line comments' }} in
      the diff.
    </p>
    <div class="generic-comments">
      <article v-for="(item, index) in genericComments" :key="index" class="generic-comment">
        <p class="anchor-position">Generic comment · Saved</p>
        <p class="generic-comment-body">{{ item.body }}</p>
      </article>
      <form v-if="!finished" @submit.prevent="saveGenericComment">
        <label for="generic-comment">Generic comment</label>
        <textarea
          id="generic-comment"
          v-model="genericDraft"
          :disabled="busy"
          rows="4"
          placeholder="Feedback on the Review as a whole…"
        />
        <button type="submit" class="secondary" :disabled="busy || genericDraft.trim() === ''">
          Save Generic comment
        </button>
      </form>
    </div>
    <div v-if="!finished" class="finish-review">
      <button
        data-action="fix-review-comments"
        :disabled="busy || (reviewCommentCount === 0 && !hasDraft)"
        @click="finish(JudgmentKind.FIX_REVIEW_COMMENTS)"
      >
        Fix review comments
      </button>
      <button
        data-action="approve"
        class="secondary"
        :disabled="busy"
        @click="finish(JudgmentKind.APPROVE)"
      >
        Approve
      </button>
      <p class="approval-effect">
        Approve attempts to push the reviewed Head to origin. No force push.
      </p>
      <p v-if="hasDraft">Written drafts will be saved when you finish.</p>
      <p v-else>Finish this Review session and ask your agent to revise Head.</p>
    </div>
  </section>
</template>

<style scoped>
.review-outcome {
  border-left: 3px solid var(--accent);
  padding-left: 1rem;
  font-size: 0.85rem;
  line-height: 1.6;
}
.review-outcome h3 {
  font-size: inherit;
}
.generic-comments {
  margin-top: 1.25rem;
}
.generic-comments button {
  margin-top: 0.6rem;
  width: 100%;
}
.generic-comment {
  border-top: 1px solid var(--border);
  padding-top: 1rem;
}
.generic-comment-body {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 0.85rem;
  line-height: 1.6;
}
.finish-review {
  display: grid;
  gap: 0.6rem;
}
</style>
