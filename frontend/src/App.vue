<script setup lang="ts">
import { onMounted, onBeforeUnmount, nextTick, ref } from 'vue';
import { fetchDiffVersion } from './api/diffVersion';
import { fetchReviewComments, writeLineComment, fixReviewComments } from './api/reviewComments';
import DiffVersionView from './components/DiffVersionView.vue';
import { Side } from './gen/review.v1';
import type { Anchor, DiffVersion, DiffVersionOffer, LineComment } from './gen/review.v1';
import { openReviewSocket } from './reviewSocket';

const failure = ref<string | null>(null);
const offer = ref<DiffVersionOffer | null>(null);
const version = ref<DiffVersion | null>(null);
const captured = ref<LineComment[]>([]);
const anchor = ref<Anchor | null>(null);
const draft = ref('');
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

async function finish(): Promise<void> {
  if (busy.value || (captured.value.length === 0 && draft.value.trim() === '')) return;
  busy.value = true;
  failure.value = null;
  try {
    if (anchor.value !== null && draft.value.trim() !== '') await captureDraft();
    await fixReviewComments();
    finished.value = true;
    anchor.value = null;
    draft.value = '';
  } catch (error) {
    failure.value = error instanceof Error ? error.message : String(error);
  } finally {
    busy.value = false;
  }
}

function protectDraft(event: BeforeUnloadEvent): void {
  if (draft.value.trim() !== '' && !finished.value) event.preventDefault();
}

onMounted(async () => {
  window.addEventListener('beforeunload', protectDraft);
  try {
    version.value = await fetchDiffVersion('latest');
    captured.value = await fetchReviewComments();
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
  <main class="review">
    <header class="topbar">
      <div>
        <p class="eyebrow">LOCAL REVIEW</p>
        <h1>Review the change.</h1>
      </div>
      <span class="local-badge">Local · Offline</span>
    </header>
    <section v-if="finished" class="completion" role="status">
      <p class="eyebrow">FIX REVIEW COMMENTS</p>
      <h2>Review sent to your agent</h2>
      <p>Your Line comments are on stdout. You can close this tab and return to your agent.</p>
    </section>
    <template v-else>
      <p v-if="failure !== null" class="failure" role="alert">{{ failure }}</p>
      <p v-if="offer !== null" class="offer">
        A newer Diff version is available: {{ offer.number }}.
      </p>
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
            <span class="count">{{ captured.length }}</span>
          </div>
          <p v-if="captured.length === 0" class="empty-feedback">
            Select a line number to leave feedback. Your Line comments appear beside the code.
          </p>
          <p v-else class="empty-feedback">
            {{ captured.length }} saved
            {{ captured.length === 1 ? 'Line comment' : 'Line comments' }} in the diff.
          </p>
          <div class="finish-review">
            <button
              data-action="fix-review-comments"
              :disabled="busy || (captured.length === 0 && draft.trim() === '')"
              @click="finish"
            >
              Fix review comments
            </button>
            <p v-if="anchor !== null && draft.trim() !== ''">
              Your draft will be saved when you finish.
            </p>
            <p v-else>Finish this Review session and ask your agent to revise Head.</p>
          </div>
        </aside>
      </div>
      <p v-else-if="failure === null" class="loading">Opening your diff…</p>
    </template>
  </main>
</template>

<style>
:root {
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  font-synthesis: none;
  color-scheme: light;
  --page: #f5f6f2;
  --surface: #ffffff;
  --surface-raised: #f0f3ed;
  --border: #dce2da;
  --text: #23322c;
  --muted: #627366;
  --line-number: #6b7c69;
  --accent: #245c46;
  --accent-text: #ffffff;
  --accent-soft: #d3e6cf;
  --addition: #ecf7e9;
  --deletion: #fff0ec;
  --warning: #fff1dd;
  --warning-border: #dfbe82;
  --focus: #b27b32;
  color: var(--text);
  background: var(--page);
}
@media (prefers-color-scheme: dark) {
  :root {
    color-scheme: dark;
    --page: #111713;
    --surface: #18201b;
    --surface-raised: #202b23;
    --border: #36483b;
    --text: #e0e8df;
    --muted: #acbcad;
    --line-number: #a0b29e;
    --accent: #9bd3a9;
    --accent-text: #102b1c;
    --accent-soft: #304c36;
    --addition: #1d3425;
    --deletion: #3b2623;
    --warning: #392f1e;
    --warning-border: #8c7449;
    --focus: #e7bd77;
  }
}
* {
  box-sizing: border-box;
}
body {
  margin: 0;
}
button,
textarea {
  font: inherit;
}
button {
  cursor: pointer;
  border: 0;
  border-radius: 6px;
  background: var(--accent);
  color: var(--accent-text);
  padding: 0.65rem 0.9rem;
  font-size: 0.85rem;
  font-weight: 600;
}
button:disabled {
  cursor: default;
  opacity: 0.45;
}
button:focus-visible,
a:focus-visible {
  outline: 3px solid var(--focus);
  outline-offset: 3px;
}
button:hover:enabled {
  filter: brightness(1.12);
}
code,
pre {
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
}
.topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 1.5rem 2rem;
  background: var(--surface);
  border-bottom: 1px solid var(--border);
}
.eyebrow {
  font-size: 0.65rem;
  font-weight: 750;
  letter-spacing: 0.14em;
  color: var(--muted);
  margin: 0 0 0.45rem;
}
h1 {
  font-size: 1.45rem;
  letter-spacing: -0.035em;
  margin: 0;
  font-weight: 600;
}
.local-badge {
  border: 1px solid var(--border);
  padding: 0.35rem 0.6rem;
  border-radius: 20px;
  font-size: 0.75rem;
  color: var(--muted);
}
.workspace {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 260px;
  gap: 1.75rem;
  padding: 1.75rem 2rem;
  max-width: 1800px;
  margin: auto;
  align-items: start;
}
.diff-panel {
  min-width: 0;
}
.review-pair {
  display: flex;
  gap: 0.75rem;
  align-items: center;
  font-size: 0.8rem;
  flex-wrap: wrap;
}
.review-pair code {
  margin-left: 0.3rem;
  color: var(--muted);
}
.version-number {
  margin-left: auto;
  color: var(--muted);
  font-size: 0.75rem;
}
.diff-rule {
  color: var(--muted);
  font-size: 0.8rem;
  margin: 0.8rem 0 1.5rem;
}
.feedback-panel {
  position: sticky;
  top: 1.5rem;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 9px;
  padding: 1.25rem;
}
.feedback-heading {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1.25rem;
}
.feedback-heading h2 {
  font-size: 1rem;
  margin: 0;
}
.count {
  border-radius: 5px;
  background: var(--surface-raised);
  font-size: 0.75rem;
  padding: 0.2rem 0.5rem;
}
.empty-feedback,
.finish-review p {
  font-size: 0.8rem;
  line-height: 1.6;
  color: var(--muted);
}
.anchor-position {
  font-size: 0.7rem;
  color: var(--muted);
  margin-top: 0;
}
label {
  display: block;
  font-size: 0.8rem;
  margin: 0 0 0.6rem;
}
textarea {
  width: 100%;
  resize: vertical;
  border: 1px solid var(--border);
  border-radius: 5px;
  padding: 0.7rem;
  font-size: 0.85rem;
  line-height: 1.5;
  color: var(--text);
  background: var(--surface);
}
textarea:focus {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}
.editor-actions {
  display: flex;
  gap: 0.5rem;
  justify-content: flex-end;
  margin-top: 0.6rem;
}
.secondary {
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--border);
}
.line-comment-body {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 0.85rem;
  line-height: 1.6;
}
.finish-review {
  border-top: 1px solid var(--border);
  padding-top: 1rem;
  margin-top: 0.75rem;
}
.finish-review > button {
  width: 100%;
}
.finish-review p {
  font-size: 0.7rem;
  margin-bottom: 0;
}
.failure,
.offer {
  margin: 1.5rem 2rem;
  padding: 1rem;
  background: var(--warning);
  border: 1px solid var(--warning-border);
  border-radius: 6px;
}
.completion {
  max-width: 600px;
  margin: 6rem auto;
  padding: 2rem;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 9px;
  line-height: 1.6;
}
.loading {
  padding: 2rem;
}
@media (max-width: 900px) {
  .workspace {
    grid-template-columns: minmax(0, 1fr);
    padding: 1rem;
  }
  .feedback-panel {
    position: static;
  }
  .topbar {
    padding: 1.25rem 1rem;
  }
}
</style>
