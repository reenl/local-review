<script setup lang="ts">
import { computed } from 'vue';
import ReviewThreadView from './ReviewThreadView.vue';
import { displayAnchor, lineCommentHeading } from '../lineCommentDisplay';
import { Side } from '../gen/review.v1';
import type { Anchor, DiffRow, LineComment } from '../gen/review.v1';

const props = defineProps<{
  row: DiffRow;
  path: string;
  version: number;
  side?: Side;
  disabled?: boolean;
  lineComments: LineComment[];
  selectedAnchor: Anchor | null;
  highlightedLine?: string;
}>();
const emit = defineEmits<{ selectLine: [anchor: Anchor] }>();
const sideName = computed(() => ((props.side ?? props.row.side) === Side.BASE ? 'Base' : 'Head'));

function anchoredHere(anchor: Anchor | undefined | null): boolean {
  if (anchor?.path !== props.path) return false;
  if (props.side !== undefined && anchor.side !== props.side) return false;
  return anchor.side === Side.BASE
    ? anchor.end_line === props.row.old_line
    : anchor.end_line === props.row.new_line;
}

const captured = computed(() =>
  props.lineComments.filter((item) => anchoredHere(displayAnchor(item, props.version))),
);
</script>

<template>
  <div
    class="row"
    :data-file="path"
    :data-side="sideName"
    :class="{
      addition: row.old_line === undefined,
      deletion: row.new_line === undefined,
      'split-row': side !== undefined,
    }"
    :data-old-line="row.old_line ?? ''"
    :data-new-line="row.new_line ?? ''"
  >
    <span v-if="side !== Side.HEAD" class="old-line">
      <button
        v-if="row.old_line !== undefined"
        class="line-number"
        :disabled="disabled"
        :aria-label="`Write Line comment on Base line ${row.old_line} in ${path}`"
        @click="
          emit('selectLine', {
            path,
            side: Side.BASE,
            start_line: row.old_line,
            end_line: row.old_line,
          })
        "
      >
        {{ row.old_line }}
      </button>
    </span>
    <span v-if="side !== Side.BASE" class="new-line">
      <button
        v-if="row.new_line !== undefined"
        class="line-number"
        :disabled="disabled"
        :aria-label="`Write Line comment on Head line ${row.new_line} in ${path}`"
        @click="
          emit('selectLine', {
            path,
            side: Side.HEAD,
            start_line: row.new_line,
            end_line: row.new_line,
          })
        "
      >
        {{ row.new_line }}
      </button>
    </span>
    <span class="change-marker" aria-hidden="true">{{
      row.old_line === undefined ? '+' : row.new_line === undefined ? '−' : ''
    }}</span>
    <span v-if="highlightedLine !== undefined" class="text" v-html="highlightedLine" />
    <span v-else class="text">{{ row.text }}</span>
  </div>
  <ReviewThreadView
    v-for="(item, index) in captured"
    :key="item.thread?.id ?? index"
    class="line-comment"
    :thread="item.thread"
    :body="item.body"
    :heading="lineCommentHeading(item)"
    :outdated="item.display?.outdated"
    :quote="item.display?.outdated ? item.quoted_text : undefined"
  />
  <div v-if="anchoredHere(selectedAnchor)" class="inline-editor">
    <slot name="editor" />
  </div>
</template>
