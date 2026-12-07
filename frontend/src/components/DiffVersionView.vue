<script setup lang="ts">
import { ref } from 'vue';
import FileTree from './FileTree.vue';
import { Side } from '../gen/review.v1';
import type { Anchor, DiffRow, DiffVersion, LineComment } from '../gen/review.v1';

const props = withDefaults(
  defineProps<{
    version: DiffVersion;
    disabled?: boolean;
    lineComments?: LineComment[];
    selectedAnchor?: Anchor | null;
  }>(),
  { lineComments: () => [], selectedAnchor: null },
);
const emit = defineEmits<{ selectLine: [anchor: Anchor] }>();
const selectedPath = ref<string | null>(null);

function sideName(row: DiffRow): string {
  if (row.side === Side.BASE) {
    return 'Base';
  }
  return row.side === Side.HEAD ? 'Head' : 'Unspecified';
}

function anchoredHere(anchor: Anchor | undefined | null, path: string, row: DiffRow): boolean {
  if (anchor?.path !== path) return false;
  return anchor.side === Side.BASE
    ? anchor.end_line === row.old_line
    : anchor.end_line === row.new_line;
}

function lineCommentsHere(path: string, row: DiffRow): LineComment[] {
  return props.lineComments.filter(
    (item) => item.diff_version === props.version.number && anchoredHere(item.anchor, path, row),
  );
}

function navigateFile(index: number): void {
  selectedPath.value = props.version.files[index]?.path ?? null;
  document.getElementById(`file-${index}`)?.scrollIntoView({ block: 'start' });
}

function shown(number: number | undefined): string {
  return number === undefined ? '' : String(number);
}
</script>

<template>
  <section class="diff-version" :data-version="version.number">
    <FileTree :files="version.files" :selected-path="selectedPath" @select="navigateFile" />
    <div class="file-content">
      <section
        v-for="(file, index) in version.files"
        :id="`file-${index}`"
        :key="file.path"
        class="file"
        :data-file="file.path"
      >
        <h2>
          <span v-if="file.old_path">{{ file.old_path }} → </span>{{ file.path }}
        </h2>
        <p v-if="file.hunks.length === 0" class="no-hunks">No text hunks in this file.</p>
        <div
          v-for="(hunk, hunkIndex) in file.hunks"
          :key="hunkIndex"
          class="hunk"
          :data-file="file.path"
          :data-old-start="shown(hunk.old_start)"
          :data-new-start="shown(hunk.new_start)"
        >
          <template v-for="(row, rowIndex) in hunk.rows" :key="rowIndex">
            <div
              class="row"
              :data-file="file.path"
              :data-side="sideName(row)"
              :class="{
                addition: row.old_line === undefined,
                deletion: row.new_line === undefined,
              }"
              :data-old-line="shown(row.old_line)"
              :data-new-line="shown(row.new_line)"
            >
              <span class="old-line"
                ><button
                  v-if="row.old_line !== undefined"
                  class="line-number"
                  :disabled="disabled"
                  :aria-label="`Write Line comment on Base line ${row.old_line} in ${file.path}`"
                  @click="
                    emit('selectLine', {
                      path: file.path,
                      side: Side.BASE,
                      start_line: row.old_line,
                      end_line: row.old_line,
                    })
                  "
                >
                  {{ row.old_line }}
                </button></span
              >
              <span class="new-line"
                ><button
                  v-if="row.new_line !== undefined"
                  class="line-number"
                  :disabled="disabled"
                  :aria-label="`Write Line comment on Head line ${row.new_line} in ${file.path}`"
                  @click="
                    emit('selectLine', {
                      path: file.path,
                      side: Side.HEAD,
                      start_line: row.new_line,
                      end_line: row.new_line,
                    })
                  "
                >
                  {{ row.new_line }}
                </button></span
              >
              <span class="change-marker" aria-hidden="true">{{
                row.old_line === undefined ? '+' : row.new_line === undefined ? '−' : ''
              }}</span>
              <span class="text">{{ row.text }}</span>
            </div>
            <article
              v-for="(item, lineCommentIndex) in lineCommentsHere(file.path, row)"
              :key="lineCommentIndex"
              class="line-comment"
            >
              <p class="anchor-position">
                {{ item.anchor?.side === Side.BASE ? 'Base' : 'Head' }} line
                {{ item.anchor?.start_line }} · Saved
              </p>
              <p class="line-comment-body">{{ item.body }}</p>
            </article>
            <div v-if="anchoredHere(selectedAnchor, file.path, row)" class="inline-editor">
              <slot name="editor" />
            </div>
          </template>
        </div>
      </section>
    </div>
  </section>
</template>

<style>
.diff-version {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  align-items: start;
  gap: 1.25rem;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.8rem;
}
.file-content {
  min-width: 0;
}
@media (max-width: 700px) {
  .diff-version {
    grid-template-columns: minmax(0, 1fr);
  }
}
.file {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 7px;
  margin-bottom: 1.5rem;
  overflow: hidden;
  scroll-margin-top: calc(var(--header-height) + 1rem);
}
.file h2 {
  font-size: 0.8rem;
  background: var(--surface-raised);
  margin: 0;
  padding: 0.9rem 1rem;
  border-bottom: 1px solid var(--border);
  overflow-wrap: anywhere;
}
.hunk {
  overflow-x: auto;
  padding: 0.5rem 0;
}
.hunk + .hunk {
  border-top: 1px dashed var(--border);
}
.row {
  display: grid;
  grid-template-columns: 3rem 3rem 1.5rem minmax(max-content, 1fr);
  min-width: max-content;
  line-height: 1.8;
}
.old-line,
.new-line {
  text-align: right;
  color: var(--line-number);
  user-select: none;
}
.line-number {
  background: transparent;
  color: var(--line-number);
  padding: 0 0.5rem;
  width: 100%;
  border-radius: 0;
  font: inherit;
}
.line-number:hover:enabled {
  color: var(--text);
  background: var(--accent-soft);
  text-decoration: underline;
}
.change-marker {
  text-align: center;
  color: var(--muted);
  user-select: none;
}
.text {
  white-space: pre;
  tab-size: 4;
  padding: 0 1rem 0 0.4rem;
}
.addition {
  background: var(--addition);
}
.deletion {
  background: var(--deletion);
}
.no-hunks {
  color: var(--muted);
  padding: 0.5rem 1rem;
}
.line-comment,
.inline-editor {
  margin: 0.6rem 1rem 0.8rem 6rem;
  padding: 1rem 1.25rem;
  border: 1px solid var(--border);
  border-left: 3px solid var(--accent);
  border-radius: 6px;
  background: var(--surface-raised);
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
}
.line-comment .line-comment-body {
  margin-bottom: 0;
}
@media (max-width: 600px) {
  .line-comment,
  .inline-editor {
    margin-left: 1rem;
  }
}
.line-comment-body {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 0.85rem;
  line-height: 1.6;
}
</style>
