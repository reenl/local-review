<script setup lang="ts">
import { Side } from '../gen/review.v1';
import type { Anchor, DiffRow, DiffVersion } from '../gen/review.v1';

defineProps<{ version: DiffVersion; disabled?: boolean }>();
const emit = defineEmits<{ selectLine: [anchor: Anchor] }>();

function sideName(row: DiffRow): string {
  if (row.side === Side.BASE) {
    return 'Base';
  }
  return row.side === Side.HEAD ? 'Head' : 'Unspecified';
}

function shown(number: number | undefined): string {
  return number === undefined ? '' : String(number);
}
</script>

<template>
  <section class="diff-version" :data-version="version.number">
    <ol class="files">
      <li v-for="(file, index) in version.files" :key="file.path" :data-file="file.path">
        <a :href="`#file-${index}`">{{ file.path }}</a>
      </li>
    </ol>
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
        <div
          v-for="(row, rowIndex) in hunk.rows"
          :key="rowIndex"
          class="row"
          :data-file="file.path"
          :data-side="sideName(row)"
          :class="{ addition: row.old_line === undefined, deletion: row.new_line === undefined }"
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
          <span class="side">{{ sideName(row) }}</span>
          <span class="text">{{ row.text }}</span>
        </div>
      </div>
    </section>
  </section>
</template>

<style>
.diff-version {
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.8rem;
}
.files {
  list-style: none;
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
  margin-bottom: 1.5rem;
}
.files a {
  display: block;
  color: #536959;
  text-decoration: none;
  border: 1px solid #dce2da;
  border-radius: 4px;
  background: #fff;
  padding: 0.4rem 0.6rem;
  font-size: 0.7rem;
  overflow-wrap: anywhere;
}
.file {
  background: white;
  border: 1px solid #dce2da;
  border-radius: 7px;
  margin-bottom: 1.5rem;
  overflow: hidden;
  scroll-margin-top: 1rem;
}
.file h2 {
  font-size: 0.8rem;
  background: #f0f3ed;
  margin: 0;
  padding: 0.9rem 1rem;
  border-bottom: 1px solid #dce2da;
  overflow-wrap: anywhere;
}
.hunk {
  overflow-x: auto;
  padding: 0.5rem 0;
}
.hunk + .hunk {
  border-top: 1px dashed #cfd9cb;
}
.row {
  display: grid;
  grid-template-columns: 3rem 3rem 3.5rem minmax(max-content, 1fr);
  min-width: max-content;
  line-height: 1.8;
}
.old-line,
.new-line {
  text-align: right;
  color: #8d9b8c;
  user-select: none;
}
.line-number {
  background: transparent;
  color: #6b7c69;
  padding: 0 0.5rem;
  width: 100%;
  border-radius: 0;
  font: inherit;
}
.line-number:hover:enabled {
  color: #194930;
  background: #d3e6cf;
  text-decoration: underline;
}
.side {
  font-size: 0.6rem;
  color: #83917e;
  text-align: center;
  padding-top: 0.25rem;
  user-select: none;
}
.text {
  white-space: pre;
  tab-size: 4;
  padding: 0 1rem 0 0.4rem;
}
.addition {
  background: #ecf7e9;
}
.deletion {
  background: #fff0ec;
}
.deletion .side {
  color: #b77462;
}
.addition .side {
  color: #5e8a4d;
}
.no-hunks {
  color: #6b776f;
  padding: 0.5rem 1rem;
}
</style>
