<script setup lang="ts">
import { computed, provide, reactive, watch, onMounted, onBeforeUnmount, nextTick, ref } from 'vue';
import { fetchDiffVersion } from '../api/diffVersion';
import { openReviewClient } from '../api/reviewClient';
import {
  fetchReviewComments,
  writeLineComment,
  writeGenericComment,
  takeJudgment,
  writeReviewReply,
  resolveReviewThread,
} from '../api/reviewComments';
import { displayAnchor, lineCommentHeading } from '../lineCommentDisplay';
import ReviewThreadView from '../components/ReviewThreadView.vue';
import { reviewThreadControls } from '../reviewThreads';
import DiffVersionView from '../components/DiffVersionView.vue';
import { JudgmentKind } from '../gen/review.v1';
import type {
  Anchor,
  DiffVersion,
  DiffVersionOffer,
  GenericComment,
  LineComment,
  ReviewThread,
} from '../gen/review.v1';
import { openReviewSocket } from '../reviewSocket';

const failure = ref<string | null>(null);
const offer = ref<DiffVersionOffer | null>(null);
const version = ref<DiffVersion | null>(null);
const captured = ref<LineComment[]>([]);
const sidebarOpen = ref(false);
const unplacedLineComments = computed(() =>
  captured.value.filter(
    (item) => version.value !== null && displayAnchor(item, version.value.number) === undefined,
  ),
);
watch(unplacedLineComments, (items, previous) => {
  const location = (item: LineComment): string => JSON.stringify([item.diff_version, item.anchor]);
  const previousLocations = new Set(previous.map(location));
  if (items.some((item) => !previousLocations.has(location(item)))) sidebarOpen.value = true;
});
const genericComments = ref<GenericComment[]>([]);
const genericDraft = ref('');
const reviewCommentCount = computed(() => captured.value.length + genericComments.value.length);
const anchor = ref<Anchor | null>(null);
const draft = ref('');
const replyDrafts = reactive(new Map<number, string>());
const hasDraft = computed(
  () =>
    draft.value.trim() !== '' ||
    genericDraft.value.trim() !== '' ||
    [...replyDrafts.values()].some((body) => body.trim() !== ''),
);
const busy = ref(false);
const judgment = ref<JudgmentKind | null>(null);
const finished = computed(() => judgment.value !== null);
const pendingThreads = reactive(new Set<number>());
const collapsedThreads = reactive(new Set<number>());
const threadErrors = reactive(new Map<number, string>());
const interactionBusy = computed(() => busy.value || pendingThreads.size > 0);
const unresolvedThreadCount = computed(
  () =>
    [...captured.value, ...genericComments.value].filter((item) => !item.thread?.resolved).length,
);
provide(reviewThreadControls, {
  collapsed: collapsedThreads,
  drafts: replyDrafts,
  errors: threadErrors,
  disabled: interactionBusy,
  readOnly: finished,
  reply: replyToThread,
  resolve: resolveThread,
});

function updateThread(updated: ReviewThread): void {
  for (const item of [...captured.value, ...genericComments.value]) {
    if (item.thread?.id === updated.id) item.thread = updated;
  }
}

async function captureReply(id: number): Promise<void> {
  const body = replyDrafts.get(id) ?? '';
  if (body.trim() === '') return;
  threadErrors.delete(id);
  updateThread(await writeReviewReply(id, body));
  replyDrafts.delete(id);
}

async function threadAction(id: number, action: () => Promise<void>): Promise<void> {
  if (finished.value || interactionBusy.value) return;
  pendingThreads.add(id);
  failure.value = null;
  threadErrors.delete(id);
  try {
    await action();
  } catch (error) {
    threadErrors.set(id, error instanceof Error ? error.message : String(error));
  } finally {
    pendingThreads.delete(id);
  }
}

async function replyToThread(id: number): Promise<void> {
  await threadAction(id, () => captureReply(id));
}

async function resolveThread(id: number, resolved: boolean): Promise<void> {
  await threadAction(id, async () => {
    if (resolved) await captureReply(id);
    updateThread(await resolveReviewThread(id, resolved));
    if (resolved) collapsedThreads.add(id);
    else collapsedThreads.delete(id);
  });
}

const editor = ref<HTMLTextAreaElement | null>(null);
const reviewPopover = ref<HTMLElement | null>(null);
const reviewOpen = ref(false);
let socket: WebSocket | null = null;
let reconnect: ReturnType<typeof setTimeout> | null = null;
let unmounted = false;
let clientId: string | undefined;
let reconnectAttempt = 0;

function updateReviewOpen(event: Event): void {
  reviewOpen.value = (event as ToggleEvent).newState === 'open';
}

function connect(): void {
  if (finished.value || unmounted) return;
  socket = openReviewSocket((incoming: DiffVersionOffer) => {
    const shown = version.value;
    if (shown !== null && incoming.number > shown.number) offer.value = incoming;
  }, clientId);
  socket.addEventListener('open', () => {
    reconnectAttempt = 0;
  });
  socket.addEventListener('close', () => {
    if (!finished.value && !unmounted) {
      const delay = reconnectAttempt === 0 ? 0 : 500;
      reconnectAttempt += 1;
      reconnect = setTimeout(connect, delay);
    }
  });
}

async function acceptVersion(): Promise<void> {
  const number = offer.value?.number;
  if (number === undefined || interactionBusy.value || finished.value) return;
  busy.value = true;
  failure.value = null;
  try {
    if (anchor.value !== null && draft.value.trim() !== '') await captureDraft();
    const accepted = await fetchDiffVersion(number);
    const saved = await fetchReviewComments(accepted.number);
    captured.value = saved.line_comments;
    genericComments.value = saved.generic_comments;
    version.value = accepted;
    anchor.value = null;
    if (offer.value !== null && offer.value.number <= accepted.number) offer.value = null;
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  } finally {
    busy.value = false;
  }
}

function selectLine(selected: Anchor): void {
  if (
    finished.value ||
    interactionBusy.value ||
    (anchor.value !== null && draft.value.trim() !== '')
  )
    return;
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
  if (finished.value || interactionBusy.value || draft.value.trim() === '') return;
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
  if (finished.value || interactionBusy.value || genericDraft.value.trim() === '') return;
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
  if (finished.value || interactionBusy.value) return;
  if (
    kind === JudgmentKind.FIX_REVIEW_COMMENTS &&
    unresolvedThreadCount.value === 0 &&
    !hasDraft.value
  )
    return;
  busy.value = true;
  failure.value = null;
  try {
    if (anchor.value !== null && draft.value.trim() !== '') await captureDraft();
    await captureGenericDraft();
    for (const id of replyDrafts.keys()) await captureReply(id);
    await takeJudgment(kind, version.value?.number);
    reviewPopover.value?.hidePopover();
    reviewOpen.value = false;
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
    const client = await openReviewClient();
    if (unmounted) return;
    clientId = client.id;
    version.value = await fetchDiffVersion(client.accepted_version);
    const saved = await fetchReviewComments(version.value.number);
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
    <h1>Local Review</h1>
    <div v-if="version !== null" class="review-pair">
      <span class="review-ref" aria-label="Base">
        <span class="ref-name" :title="version.base_ref">{{ version.base_ref }}</span>
        <code :title="version.base_oid">{{ version.base_oid.slice(0, 10) }}</code>
      </span>
      <span class="review-direction" aria-hidden="true">←</span>
      <span class="review-ref" aria-label="Head">
        <span class="ref-name" :title="version.head_ref">{{ version.head_ref }}</span>
        <code :title="version.head_oid">{{ version.head_oid.slice(0, 10) }}</code>
      </span>
      <span class="version-number">Diff version {{ version.number }}</span>
    </div>
    <span
      v-if="finished"
      class="review-toggle review-complete"
      role="status"
      :title="
        judgment === JudgmentKind.APPROVE ? 'Review approved' : 'Fix review comments requested'
      "
      >Review complete</span
    >
    <button
      v-else
      type="button"
      class="review-toggle"
      aria-haspopup="dialog"
      aria-controls="review-panel"
      popovertarget="review-panel"
      :aria-expanded="reviewOpen"
      :disabled="version === null"
    >
      Review <span v-if="reviewCommentCount > 0" class="count">{{ reviewCommentCount }}</span>
      <svg
        class="review-chevron"
        viewBox="0 0 12 12"
        fill="none"
        stroke="currentColor"
        aria-hidden="true"
      >
        <path d="m3 4.5 3 3 3-3" />
      </svg>
    </button>
  </header>
  <p v-if="version?.base_guess" class="base-guess">Base guessed from {{ version.base_guess }}.</p>
  <p v-if="failure !== null && !reviewOpen" class="failure" role="alert">{{ failure }}</p>
  <div
    v-if="version !== null"
    class="workspace"
    :class="{ 'with-review-sidebar': sidebarOpen && reviewCommentCount > 0 }"
  >
    <div class="diff-panel">
      <DiffVersionView
        :version="version"
        :line-comments="captured"
        :selected-anchor="anchor"
        :disabled="finished || interactionBusy || anchor !== null"
        @select-line="selectLine"
      >
        <template #actions>
          <button
            v-if="offer !== null && !finished"
            type="button"
            class="reload-code"
            data-action="reload-code"
            :title="`Load Diff version ${offer.number}`"
            :disabled="interactionBusy"
            @click="acceptVersion"
          >
            <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" aria-hidden="true">
              <path d="M16 8a6 6 0 1 0 0 4M16 3v5h-5" />
            </svg>
            Reload code
          </button>
        </template>
        <template #layout-actions>
          <button
            v-if="reviewCommentCount > 0"
            type="button"
            class="sidebar-toggle secondary"
            aria-controls="review-sidebar"
            :aria-expanded="sidebarOpen"
            :aria-label="sidebarOpen ? 'Hide review sidebar' : 'Show review sidebar'"
            :title="sidebarOpen ? 'Hide review sidebar' : 'Show review sidebar'"
            @click="sidebarOpen = !sidebarOpen"
          >
            <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" aria-hidden="true">
              <rect x="2" y="3" width="16" height="14" rx="2" />
              <path d="M13 3v14" />
            </svg>
          </button>
        </template>
        <template #editor>
          <form v-if="anchor !== null" @submit.prevent="saveLineComment">
            <label for="line-comment">What needs to change?</label>
            <textarea
              id="line-comment"
              ref="editor"
              v-model="draft"
              :disabled="interactionBusy"
              rows="4"
              placeholder="Describe the change you want…"
            />
            <div class="editor-actions">
              <button
                type="button"
                class="secondary"
                :disabled="interactionBusy"
                @click="
                  anchor = null;
                  draft = '';
                "
              >
                Cancel
              </button>
              <button type="submit" :disabled="interactionBusy || draft.trim() === ''">
                {{ busy ? 'Saving…' : 'Save Line comment' }}
              </button>
            </div>
          </form>
        </template>
      </DiffVersionView>
    </div>
    <aside
      v-if="reviewCommentCount > 0"
      v-show="sidebarOpen"
      id="review-sidebar"
      class="review-sidebar"
      aria-label="Review comments"
    >
      <div class="sidebar-heading">
        <h2>
          Review comments <span class="count">{{ reviewCommentCount }}</span>
        </h2>
        <button
          type="button"
          class="secondary"
          aria-label="Close review sidebar"
          @click="sidebarOpen = false"
        >
          ✕
        </button>
      </div>
      <article v-for="(item, index) in captured" :key="index" class="sidebar-line-comment">
        <p class="anchor-position">
          {{ item.anchor?.path }}
        </p>
        <p
          v-if="version !== null && displayAnchor(item, version.number) === undefined"
          class="empty-feedback"
        >
          This location is absent from the displayed diff.
        </p>
        <ReviewThreadView
          :thread="item.thread"
          :body="item.body"
          :heading="lineCommentHeading(item)"
          :quote="item.quoted_text"
          :outdated="item.display?.outdated"
        />
      </article>
      <ReviewThreadView
        v-for="(item, index) in genericComments"
        :key="item.thread?.id ?? index"
        class="generic-comment"
        :thread="item.thread"
        :body="item.body"
        heading="Generic comment"
      />
    </aside>
  </div>
  <p v-else-if="failure === null" class="loading">Opening your diff…</p>
  <section
    v-if="finished && genericComments.length > 0"
    class="completed-comments"
    aria-label="Saved Generic comments"
  >
    <h2>Generic comments</h2>
    <ReviewThreadView
      v-for="(item, index) in genericComments"
      :key="item.thread?.id ?? index"
      class="generic-comment"
      :thread="item.thread"
      :body="item.body"
      heading="Generic comment"
    />
  </section>
  <section
    v-if="!finished"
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
    <p v-if="captured.length === 0 && !finished" class="empty-feedback">
      Use a line number for feedback on code, or write a Generic comment below.
    </p>
    <p v-else-if="captured.length > 0" class="empty-feedback">
      {{ captured.length }} saved {{ captured.length === 1 ? 'Line comment' : 'Line comments' }} in
      total.
      <button
        v-if="captured.length > 0"
        type="button"
        class="secondary"
        @click="
          sidebarOpen = true;
          reviewPopover?.hidePopover();
        "
      >
        View saved Review comments
      </button>
    </p>
    <div class="generic-comments">
      <ReviewThreadView
        v-for="(item, index) in genericComments"
        :key="item.thread?.id ?? index"
        class="generic-comment"
        :thread="item.thread"
        :body="item.body"
        heading="Generic comment"
      />
      <form v-if="!finished" @submit.prevent="saveGenericComment">
        <label for="generic-comment">Generic comment</label>
        <textarea
          id="generic-comment"
          v-model="genericDraft"
          :disabled="interactionBusy"
          rows="4"
          placeholder="Feedback on the Review as a whole…"
        />
        <button
          type="submit"
          class="secondary"
          :disabled="interactionBusy || genericDraft.trim() === ''"
        >
          Save Generic comment
        </button>
      </form>
    </div>
    <div v-if="!finished" class="finish-review">
      <button
        data-action="fix-review-comments"
        :disabled="interactionBusy || (unresolvedThreadCount === 0 && !hasDraft)"
        @click="finish(JudgmentKind.FIX_REVIEW_COMMENTS)"
      >
        Fix review comments
      </button>
      <button
        data-action="approve"
        class="secondary"
        :disabled="interactionBusy"
        @click="finish(JudgmentKind.APPROVE)"
      >
        Approve
      </button>
      <p v-if="hasDraft">Written drafts will be saved when you finish.</p>
    </div>
  </section>
</template>

<style scoped>
.completed-comments {
  margin: 0 1rem 1rem;
  padding: 1rem;
  border: 1px solid var(--border);
  border-radius: 7px;
  background: var(--surface);
}
.completed-comments h2 {
  font-size: 0.9rem;
}

.review-sidebar {
  position: sticky;
  top: calc(var(--header-height) + 1rem);
  max-height: calc(100dvh - var(--header-height) - 2rem);
  overflow: auto;
  padding: 1rem;
  border: 1px solid var(--border);
  border-radius: 7px;
  background: var(--surface);
}
.sidebar-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  margin-bottom: 1rem;
}
.sidebar-heading h2 {
  font-size: 0.85rem;
  margin: 0;
}
.sidebar-line-comment .anchor-position {
  overflow-wrap: anywhere;
}
@media (max-width: 1000px) {
  .review-sidebar {
    position: fixed;
    z-index: 20;
    top: var(--header-height);
    right: 0;
    bottom: 0;
    width: min(360px, 100%);
    max-height: none;
    border-radius: 0;
    box-shadow: -8px 0 24px #0002;
  }
}

.sidebar-line-comment {
  border-top: 1px solid var(--border);
  padding-top: 1rem;
}
.sidebar-line-comment blockquote {
  margin: 0.75rem 0;
  padding: 0.5rem 0.75rem;
  border-left: 2px solid var(--border);
  color: var(--muted);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
}

.generic-comments {
  margin-top: 1.25rem;
}
.generic-comments button {
  margin-top: 0.6rem;
  width: 100%;
}
.generic-comment {
  margin-top: 0.75rem;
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
