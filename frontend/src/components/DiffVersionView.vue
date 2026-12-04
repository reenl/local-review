<script setup lang="ts">
import { Side } from '../gen/review.v1';
import type { DiffRow, DiffVersion } from '../gen/review.v1';

defineProps<{ version: DiffVersion }>();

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
      <li v-for="file in version.files" :key="file.path" :data-file="file.path">
        {{ file.path }}
      </li>
    </ol>
    <section v-for="file in version.files" :key="file.path" class="file" :data-file="file.path">
      <h2>{{ file.path }}</h2>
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
          :data-old-line="shown(row.old_line)"
          :data-new-line="shown(row.new_line)"
        >
          <span class="old-line">{{ shown(row.old_line) }}</span>
          <span class="new-line">{{ shown(row.new_line) }}</span>
          <span class="side">{{ sideName(row) }}</span>
          <span class="text">{{ row.text }}</span>
        </div>
      </div>
    </section>
  </section>
</template>

<style>
.diff-version {
  font-family: ui-monospace, monospace;
}

.files {
  list-style: none;
  padding: 0;
}

.row {
  display: grid;
  grid-template-columns: 4rem 4rem 4rem 1fr;
}

.old-line,
.new-line {
  text-align: right;
}
</style>
