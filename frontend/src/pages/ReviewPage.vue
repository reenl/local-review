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

const emit = defineEmits<{ complete: [judgment: JudgmentKind] }>();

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
const finished = ref(false);
const editor = ref<HTMLTextAreaElement | null>(null);
let socket: WebSocket | null = null;
let reconnect: ReturnType<typeof setTimeout> | null = null;
let unmounted = false;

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
  if (busy.value || (anchor.value !== null && draft.value.trim() !== '')) return;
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
  if (busy.value || draft.value.trim() === '') return;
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
  if (busy.value || genericDraft.value.trim() === '') return;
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
  if (busy.value) return;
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
    finished.value = true;
    anchor.value = null;
    draft.value = '';
    emit('complete', kind);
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
  <p v-if="failure !== null" class="failure" role="alert">{{ failure }}</p>
  <p v-if="offer !== null" class="offer">A newer Diff version is available: {{ offer.number }}.</p>
  <div v-if="version !== null" class="workspace">
    <div class="diff-panel">
      <div class="review-pair">
        <span
          >Base <code>{{ version.base_oid.slice(0, 10) }}</code></span
        ><span>→</span>
        <span
          >Head <code>{{ version.head_oid.slice(0, 10) }}</code></span
        >
        <span class="version-number">Diff version {{ version.number }}</span>
      </div>
      <p class="diff-rule">
        Changes from the merge base to Head. Select a line number to write a Line comment.
      </p>
      <DiffVersionView
        :version="version"
        :line-comments="captured"
        :selected-anchor="anchor"
        :disabled="busy || anchor !== null"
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
    <aside class="feedback-panel">
      <div class="feedback-heading">
        <h2>Your review</h2>
        <span class="count">{{ reviewCommentCount }}</span>
      </div>
      <p v-if="captured.length === 0" class="empty-feedback">
        Use a line number for feedback on code, or write a Generic comment below.
      </p>
      <p v-else class="empty-feedback">
        {{ captured.length }} saved
        {{ captured.length === 1 ? 'Line comment' : 'Line comments' }} in the diff.
      </p>
      <div class="generic-comments">
        <article v-for="(item, index) in genericComments" :key="index" class="generic-comment">
          <p class="anchor-position">Generic comment · Saved</p>
          <p class="generic-comment-body">{{ item.body }}</p>
        </article>
        <form @submit.prevent="saveGenericComment">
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
      <div class="finish-review">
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
    </aside>
  </div>
  <p v-else-if="failure === null" class="loading">Opening your diff…</p>
</template>

<style scoped>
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
