<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import FileTree from './FileTree.vue';
import DiffLine from './DiffLine.vue';
import DiffImage from './DiffImage.vue';
import { highlightSource } from '../highlightSource';
import { Side } from '../gen/review.v1';
import type { Anchor, DiffFile, DiffRow, DiffVersion, LineComment } from '../gen/review.v1';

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
const treeCollapsed = ref(false);
const reviewedFiles = ref(new Set<string>());
const collapsedFiles = ref(new Set<string>());
const expandedContext = ref(new Map<string, { before: number; after: number }>());

watch(
  () => props.version,
  (current, previous) => {
    if (current.number === previous.number) return;
    const previousFiles = new Map(previous.files.map((file) => [file.path, file]));
    const unchangedFiles = new Set(
      current.files
        .filter((file) => {
          const before = previousFiles.get(file.path);
          return (
            before !== undefined &&
            before.old_path === file.old_path &&
            before.binary === file.binary &&
            before.base_mode === file.base_mode &&
            before.head_mode === file.head_mode &&
            before.base_blob_oid === file.base_blob_oid &&
            before.head_blob_oid === file.head_blob_oid &&
            before.base_text === file.base_text &&
            before.head_text === file.head_text
          );
        })
        .map((file) => file.path),
    );
    for (const path of reviewedFiles.value) {
      if (!unchangedFiles.has(path)) reviewedFiles.value.delete(path);
    }
    for (const path of collapsedFiles.value) {
      if (!unchangedFiles.has(path)) collapsedFiles.value.delete(path);
    }
    expandedContext.value.clear();
  },
);

function toggleFile(path: string): void {
  if (collapsedFiles.value.has(path)) collapsedFiles.value.delete(path);
  else collapsedFiles.value.add(path);
}

function markReviewed(path: string, event: Event): void {
  const input = event.currentTarget as HTMLInputElement;
  if (input.checked) {
    reviewedFiles.value.add(path);
    collapsedFiles.value.add(path);
  } else {
    reviewedFiles.value.delete(path);
    collapsedFiles.value.delete(path);
  }
}

const layout = ref<'split' | 'unified'>('split');
const selectionSide = ref<'Base' | 'Head' | null>(null);
const highlighted = computed(() =>
  props.version.files.map((file) => ({
    base: highlightSource(file.old_path ?? file.path, file.base_text),
    head: highlightSource(file.path, file.head_text),
  })),
);

type DiffBlock = {
  key: string;
  rows: DiffRow[];
  old_start: number;
  new_start: number;
  gap?: { index: number; remaining: number; direction: 'up' | 'down' | 'both' };
};

function contextKey(file: DiffFile, index: number): string {
  return JSON.stringify([file.path, index]);
}

function expandContext(file: DiffFile, index: number): void {
  const key = contextKey(file, index);
  const current = expandedContext.value.get(key) ?? { before: 0, after: 0 };
  expandedContext.value.set(key, {
    before: current.before + (index === 0 ? 0 : index === file.hunks.length ? 20 : 10),
    after: current.after + (index === file.hunks.length ? 0 : index === 0 ? 20 : 10),
  });
}

function blocks(file: DiffFile): DiffBlock[] {
  const result: DiffBlock[] = [];
  function appendRows(key: string, rows: DiffRow[], oldStart?: number, newStart?: number): void {
    if (rows.length === 0) return;
    result.push({
      key,
      rows,
      old_start: oldStart ?? rows[0]?.old_line ?? 0,
      new_start: newStart ?? rows[0]?.new_line ?? 0,
    });
  }
  for (let index = 0; index <= file.hunks.length; index++) {
    const context = file.context_gaps.find((gap) => gap.before_hunk === index);
    if (context !== undefined) {
      const expanded = expandedContext.value.get(contextKey(file, index)) ?? {
        before: 0,
        after: 0,
      };
      const remaining = context.rows.length - expanded.before - expanded.after;
      if (remaining < 5) appendRows(`context-${index}`, context.rows);
      else {
        appendRows(`context-before-${index}`, context.rows.slice(0, expanded.before));
        result.push({
          key: `gap-${index}`,
          rows: [],
          old_start: 0,
          new_start: 0,
          gap: {
            index,
            remaining,
            direction: index === 0 ? 'up' : index === file.hunks.length ? 'down' : 'both',
          },
        });
        if (expanded.after > 0)
          appendRows(`context-after-${index}`, context.rows.slice(-expanded.after));
      }
    }
    const hunk = file.hunks[index];
    if (hunk !== undefined) appendRows(`hunk-${index}`, hunk.rows, hunk.old_start, hunk.new_start);
  }
  return result;
}

function highlightedLine(index: number, row: DiffRow, side: Side = row.side): string | undefined {
  const source = highlighted.value[index];
  const number = side === Side.BASE ? row.old_line : row.new_line;
  if (source === undefined || number === undefined) return undefined;
  const line = (side === Side.BASE ? source.base : source.head)?.[number - 1];
  return line?.text === row.text ? line.html : undefined;
}

function startSelection(event: PointerEvent): void {
  if (event.button !== 0 || !(event.target instanceof Element)) return;
  const code = event.target.closest('.row .text');
  const selection = window.getSelection();
  if (
    code !== null &&
    event.shiftKey &&
    selectionSide.value !== null &&
    selection !== null &&
    selection.rangeCount > 0
  )
    return;
  const side = code?.closest<HTMLElement>('.row')?.dataset.side;
  selectionSide.value = side === 'Base' || side === 'Head' ? side : null;
  if (code !== null) selection?.removeAllRanges();
}

function copySelection(event: ClipboardEvent): void {
  if (event.target instanceof Element && event.target.closest('textarea, input, [contenteditable]'))
    return;
  const selection = window.getSelection();
  if (
    selection === null ||
    selection.isCollapsed ||
    selection.rangeCount === 0 ||
    event.clipboardData === null
  )
    return;
  const range = selection.getRangeAt(0);
  const root = event.currentTarget as HTMLElement;
  const lines: string[] = [];
  for (const code of root.querySelectorAll<HTMLElement>('.row .text')) {
    if (
      layout.value === 'split' &&
      code.closest<HTMLElement>('.row')?.dataset.side !== selectionSide.value
    )
      continue;
    if (!range.intersectsNode(code)) continue;
    const part = document.createRange();
    part.selectNodeContents(code);
    if (code.contains(range.startContainer)) part.setStart(range.startContainer, range.startOffset);
    if (code.contains(range.endContainer)) part.setEnd(range.endContainer, range.endOffset);
    lines.push(part.cloneContents().textContent ?? '');
  }
  if (lines.length === 0) return;
  event.preventDefault();
  event.clipboardData.setData('text/plain', lines.join('\n'));
}

type SplitRow = { base: DiffRow | undefined; head: DiffRow | undefined };

function splitRows(rows: DiffRow[]): SplitRow[] {
  const pairs: SplitRow[] = [];
  let removed: DiffRow[] = [];
  let added: DiffRow[] = [];
  function flush(): void {
    for (let index = 0; index < Math.max(removed.length, added.length); index++) {
      pairs.push({ base: removed[index], head: added[index] });
    }
    removed = [];
    added = [];
  }
  for (const row of rows) {
    if (row.old_line !== undefined && row.new_line !== undefined) {
      flush();
      pairs.push({ base: row, head: row });
    } else if (row.old_line !== undefined) removed.push(row);
    else added.push(row);
  }
  flush();
  return pairs;
}

function navigateFile(index: number): void {
  selectedPath.value = props.version.files[index]?.path ?? null;
  if (selectedPath.value !== null) collapsedFiles.value.delete(selectedPath.value);
  document.getElementById(`file-${index}`)?.scrollIntoView({ block: 'start' });
}

function shown(number: number | undefined): string {
  return number === undefined ? '' : String(number);
}
</script>

<template>
  <section
    class="diff-version"
    :class="{ 'tree-collapsed': treeCollapsed }"
    :data-version="version.number"
    :data-selection-side="selectionSide"
    @pointerdown="startSelection"
    @copy="copySelection"
  >
    <FileTree
      id="file-tree"
      v-show="!treeCollapsed"
      :files="version.files"
      :selected-path="selectedPath"
      @select="navigateFile"
    />
    <div class="file-content">
      <div class="diff-layout" role="group" aria-label="Diff controls">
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

        <slot name="actions" />
        <div class="layout-controls">
          <div class="layout-group" role="group" aria-label="Diff layout">
            <button
              type="button"
              class="layout-icon"
              data-layout="split"
              aria-label="Side by side"
              title="Side by side"
              :aria-pressed="layout === 'split'"
              @click="layout = 'split'"
            >
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" aria-hidden="true">
                <rect x="2" y="3" width="16" height="14" rx="2" />
                <path d="M10 3v14M5 7h2M5 10h2M13 7h2M13 10h2" />
              </svg>
            </button>
            <button
              type="button"
              class="layout-icon"
              data-layout="unified"
              aria-label="Unified"
              title="Unified"
              :aria-pressed="layout === 'unified'"
              @click="layout = 'unified'"
            >
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" aria-hidden="true">
                <rect x="2" y="3" width="16" height="14" rx="2" />
                <path d="M6 7h8M6 10h8M6 13h8" />
              </svg>
            </button>
          </div>
          <slot name="layout-actions" />
        </div>
      </div>
      <section
        v-for="(file, index) in version.files"
        :id="`file-${index}`"
        :key="file.path"
        class="file"
        :class="{ 'file-collapsed': collapsedFiles.has(file.path) }"
        :data-file="file.path"
      >
        <header class="file-header">
          <h2>
            <button
              type="button"
              class="file-toggle"
              :aria-expanded="!collapsedFiles.has(file.path)"
              :aria-controls="`file-body-${index}`"
              :aria-label="`${collapsedFiles.has(file.path) ? 'Expand' : 'Collapse'} ${file.path}`"
              @click="toggleFile(file.path)"
            >
              <span aria-hidden="true">{{ collapsedFiles.has(file.path) ? '▸' : '▾' }}</span>
              <span
                ><span v-if="file.old_path">{{ file.old_path }} → </span>{{ file.path }}</span
              >
            </button>
          </h2>
          <span v-if="file.old_path" class="file-change">Renamed</span>
          <span v-else-if="file.base_mode === 0 && file.head_mode !== 0" class="file-change"
            >Added</span
          >
          <span v-else-if="file.head_mode === 0 && file.base_mode !== 0" class="file-change"
            >Deleted</span
          >
          <label class="reviewed-file">
            <input
              type="checkbox"
              :checked="reviewedFiles.has(file.path)"
              :aria-label="`Mark ${file.path} as reviewed`"
              @change="markReviewed(file.path, $event)"
            />
            Reviewed
          </label>
        </header>
        <div :id="`file-body-${index}`" v-show="!collapsedFiles.has(file.path)" class="file-body">
          <div v-if="file.base_png.length || file.head_png.length" class="image-previews">
            <DiffImage
              v-if="file.base_png.length || file.base_mode"
              :png="file.base_png"
              :path="file.old_path ?? file.path"
              side="Base"
            />
            <DiffImage
              v-if="file.head_png.length || file.head_mode"
              :png="file.head_png"
              :path="file.path"
              side="Head"
            />
          </div>
          <p v-else-if="file.binary" class="no-hunks">Binary file.</p>
          <p
            v-if="file.base_mode && file.head_mode && file.base_mode !== file.head_mode"
            class="no-hunks"
          >
            Mode changed: {{ file.base_mode.toString(8).padStart(6, '0') }} →
            {{ file.head_mode.toString(8).padStart(6, '0') }}
          </p>
          <p v-if="!file.binary && file.hunks.length === 0" class="no-hunks">
            {{ !file.base_text && !file.head_text ? 'Empty file.' : 'No text changes.' }}
          </p>
          <template v-for="block in blocks(file)" :key="block.key">
            <div
              v-if="block.gap"
              class="context-gap"
              :class="{ 'split-context': layout === 'split' }"
            >
              <div
                v-for="side in layout === 'split' ? ['Base', 'Head'] : ['both Sides']"
                :key="side"
                class="context-side"
                :data-side="side"
              >
                <button
                  type="button"
                  class="context-expand"
                  :aria-label="`Expand lines ${block.gap.direction === 'both' ? 'in both directions' : block.gap.direction === 'up' ? 'above' : 'below'} in ${file.path} (${side})`"
                  :title="`Show more context · ${block.gap.remaining} hidden lines`"
                  @click="expandContext(file, block.gap.index)"
                >
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" aria-hidden="true">
                    <path v-if="block.gap.direction === 'up'" d="M6 4h12M12 19V8M8 12l4-4 4 4" />
                    <path
                      v-else-if="block.gap.direction === 'down'"
                      d="M6 20h12M12 5v11M8 12l4 4 4-4"
                    />
                    <path v-else d="M6 3h12M6 21h12M12 6v12M8 10l4-4 4 4M8 14l4 4 4-4" />
                  </svg>
                </button>
                <span>{{ block.gap.remaining }} hidden lines</span>
              </div>
            </div>
            <div
              v-else
              class="hunk"
              :data-file="file.path"
              :data-old-start="shown(block.old_start)"
              :data-new-start="shown(block.new_start)"
            >
              <template v-if="layout === 'split'">
                <div
                  v-for="(pair, pairIndex) in splitRows(block.rows)"
                  :key="pairIndex"
                  class="split-pair"
                >
                  <div
                    v-for="(row, sideIndex) in [pair.base, pair.head]"
                    :key="sideIndex"
                    class="split-cell"
                  >
                    <DiffLine
                      v-if="row !== undefined"
                      :row="row"
                      :highlighted-line="
                        highlightedLine(index, row, sideIndex === 0 ? Side.BASE : Side.HEAD)
                      "
                      :path="file.path"
                      :version="version.number"
                      :side="sideIndex === 0 ? Side.BASE : Side.HEAD"
                      :disabled="disabled"
                      :line-comments="lineComments"
                      :selected-anchor="selectedAnchor"
                      @select-line="emit('selectLine', $event)"
                      ><template #editor><slot name="editor" /></template
                    ></DiffLine>
                  </div>
                </div>
              </template>
              <template v-else>
                <DiffLine
                  v-for="(row, rowIndex) in block.rows"
                  :key="rowIndex"
                  :row="row"
                  :highlighted-line="highlightedLine(index, row)"
                  :path="file.path"
                  :version="version.number"
                  :disabled="disabled"
                  :line-comments="lineComments"
                  :selected-anchor="selectedAnchor"
                  @select-line="emit('selectLine', $event)"
                  ><template #editor><slot name="editor" /></template
                ></DiffLine>
              </template>
            </div>
          </template>
          <p v-if="file.base_no_newline" class="no-hunks">Base has no trailing newline.</p>
          <p v-if="file.head_no_newline" class="no-hunks">Head has no trailing newline.</p>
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
  column-gap: 1.25rem;
  row-gap: 0.75rem;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.8rem;
}
.file-content {
  min-width: 0;
  user-select: none;
}
.diff-version.tree-collapsed {
  grid-template-columns: minmax(0, 1fr);
}
.file-content .text,
.file-content .line-comment,
.file-content .inline-editor {
  user-select: text;
}
.diff-version[data-selection-side='Base'] .split-row[data-side='Head'] .text,
.diff-version[data-selection-side='Head'] .split-row[data-side='Base'] .text {
  user-select: none;
}
.split-cell:empty {
  background: var(--empty-side);
}
.split-cell:has(> .addition) {
  background: var(--addition);
}
.split-cell:has(> .deletion) {
  background: var(--deletion);
}
.deletion .old-line {
  background: var(--deletion-gutter);
}
.addition .new-line {
  background: var(--addition-gutter);
}
.diff-layout {
  margin-bottom: 0.75rem;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 0.35rem;
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
}
.diff-layout .tree-toggle,
.layout-icon {
  display: grid;
  place-items: center;
  width: 2rem;
  height: 2rem;
  padding: 0;
}
.diff-layout .tree-toggle {
  justify-self: start;
}
.reload-code {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
  min-height: 2rem;
  padding: 0.35rem 0.65rem;
}
.diff-layout svg,
.context-expand svg {
  width: 1.15rem;
  height: 1.15rem;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.layout-controls {
  grid-column: 3;
  justify-self: end;
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.layout-group {
  display: flex;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
}
.layout-icon {
  border-radius: 0;
  color: var(--muted);
  background: transparent;
}
.layout-icon + .layout-icon {
  border-left: 1px solid var(--border);
}
.layout-icon[aria-pressed='true'] {
  color: var(--accent);
  background: var(--accent-soft);
}
.layout-icon:focus-visible {
  outline-offset: -3px;
}
.split-pair {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.split-cell + .split-cell {
  border-left: 1px solid var(--border);
}
.split-cell {
  border-left: 1px solid var(--border);
}
.split-cell {
  min-width: 0;
}
.row.split-row {
  grid-template-columns: 3rem 1.25rem minmax(0, 1fr);
  min-width: 0;
}
.split-row .text {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.split-cell .line-comment,
.split-cell .inline-editor {
  margin: 0.6rem;
  padding: 0.75rem;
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
.file-header {
  display: flex;
  align-items: center;
  background: var(--surface-raised);
  border-bottom: 1px solid var(--border);
}
.image-previews {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, 1fr);
  background-color: var(--surface);
  background-image: repeating-conic-gradient(var(--border) 0% 25%, transparent 0% 50%);
  background-size: 16px 16px;
}
.image-previews > .image-preview + .image-preview {
  border-left: 1px solid var(--border);
}
.file-collapsed .file-header {
  border-bottom: 0;
}
.file h2 {
  flex: 1;
  min-width: 0;
  font-size: 0.8rem;
  margin: 0;
}
.file-toggle {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  width: 100%;
  padding: 0.9rem 1rem;
  background: transparent;
  color: var(--text);
  font: inherit;
  font-weight: 600;
  text-align: left;
  overflow-wrap: anywhere;
}
.reviewed-file {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  align-self: stretch;
  padding: 0 1rem;
  color: var(--muted);
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  font-size: 0.75rem;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
}
.reviewed-file input {
  width: 1rem;
  height: 1rem;
  margin: 0;
  accent-color: var(--accent);
}
.hunk {
  overflow-x: auto;
}
.context-gap {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-height: 1.75rem;
  color: var(--muted);
  background: var(--surface-raised);
  font:
    0.75rem Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.context-gap.split-context {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.context-side {
  display: flex;
  align-items: center;
  min-width: 0;
  gap: 0.75rem;
}
.context-side + .context-side {
  border-left: 1px solid var(--border);
}
.context-expand {
  display: grid;
  place-items: center;
  align-self: stretch;
  width: 3rem;
  flex: none;
  min-height: 1.75rem;
  padding: 0;
  border-radius: 0;
  background: var(--accent-soft);
  color: var(--accent);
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
