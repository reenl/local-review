<script setup lang="ts">
import { computed, ref } from 'vue';
import type { DiffFile } from '../gen/review.v1';
import FileTreeBranch from './FileTreeBranch.vue';

export type FileNode = {
  name: string;
  path: string;
  index: number | null;
  children: FileNode[];
};

const props = defineProps<{ files: DiffFile[]; selectedPath: string | null }>();
const emit = defineEmits<{ select: [index: number] }>();
const filter = ref('');
const filterInput = ref<HTMLInputElement | null>(null);

function clearFilter(): void {
  filter.value = '';
  filterInput.value?.focus();
}

function sortNodes(nodes: FileNode[]): FileNode[] {
  nodes.sort(
    (a, b) => Number(a.index !== null) - Number(b.index !== null) || a.name.localeCompare(b.name),
  );
  nodes.forEach((node) => sortNodes(node.children));
  return nodes;
}

const nodes = computed(() => {
  const roots: FileNode[] = [];
  const query = filter.value.trim().toLowerCase();
  props.files.forEach((file, index) => {
    if (!file.path.toLowerCase().includes(query)) return;
    let siblings = roots;
    let path = '';
    const parts = file.path.split('/');
    parts.forEach((name, depth) => {
      path = path === '' ? name : `${path}/${name}`;
      const leaf = depth === parts.length - 1;
      let node = siblings.find((item) => item.path === path && (item.index !== null) === leaf);
      if (node === undefined) {
        node = { name, path, index: leaf ? index : null, children: [] };
        siblings.push(node);
      }
      siblings = node.children;
    });
  });
  return sortNodes(roots);
});
</script>

<template>
  <nav class="files" aria-label="Changed files">
    <div class="file-filter">
      <label for="file-filter-input" class="visually-hidden">Filter changed files</label>
      <input
        id="file-filter-input"
        ref="filterInput"
        v-model="filter"
        type="search"
        placeholder="Filter files…"
      />
      <button
        v-if="filter !== ''"
        type="button"
        class="clear-filter"
        aria-label="Clear file filter"
        title="Clear file filter"
        @click="clearFilter"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" aria-hidden="true">
          <path d="m4 4 8 8m0-8-8 8" />
        </svg>
      </button>
    </div>
    <FileTreeBranch
      v-if="nodes.length > 0"
      :key="filter"
      :nodes="nodes"
      :selected-path="selectedPath"
      @select="emit('select', $event)"
    />
    <p v-else class="no-files">No matching files.</p>
  </nav>
</template>

<style>
.files {
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  position: sticky;
  top: calc(var(--header-height) + 1rem);
  max-height: calc(100dvh - var(--header-height) - 2rem);
  overflow: auto;
  padding-right: 1rem;
  border-right: 1px solid var(--border);
  scrollbar-width: thin;
}
.file-filter {
  position: relative;
  margin-bottom: 1rem;
}
.file-filter input {
  display: block;
  width: 100%;
  min-width: 0;
  min-height: 2.75rem;
  padding: 0.55rem 3rem 0.55rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  color: var(--text);
  font: inherit;
}
.file-filter input::-webkit-search-cancel-button {
  display: none;
}
.clear-filter {
  position: absolute;
  top: 2px;
  right: 2px;
  bottom: 2px;
  display: grid;
  place-items: center;
  width: 2.5rem;
  padding: 0.5rem;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.clear-filter:hover {
  background: var(--surface-raised);
}
.clear-filter svg {
  width: 1rem;
  height: 1rem;
  stroke-width: 1.75;
}
.file-filter input:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}
.file-tree {
  list-style: none;
  margin: 0;
  padding: 0;
}
.file-tree .file-tree {
  padding-left: 1rem;
}
.file-tree summary,
.file-tree button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  width: 100%;
  padding: 0.45rem 0.5rem;
  border: 0;
  border-radius: 5px;
  color: var(--text);
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
  white-space: nowrap;
}
.file-tree summary {
  list-style: none;
}
.file-tree summary::-webkit-details-marker {
  display: none;
}
.file-tree summary:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: -2px;
}
.file-tree summary:hover,
.file-tree button:hover,
.file-tree button[aria-current='location'] {
  background: var(--surface-raised);
}
.tree-chevron {
  display: inline-block;
  color: var(--muted);
  width: 0.5rem;
  flex: none;
}
details[open] > summary > .tree-chevron {
  transform: rotate(90deg);
}
.tree-icon {
  width: 1rem;
  height: 1rem;
  flex: none;
  color: var(--muted);
}
.file-tree button {
  padding-left: 1.5rem;
}
.tree-name {
  overflow: hidden;
  text-overflow: ellipsis;
}
.no-files {
  color: var(--muted);
  padding: 0.5rem;
}
@media (max-width: 700px) {
  .files {
    position: static;
    max-height: 15rem;
    padding: 0 0 1rem;
    border-right: 0;
    border-bottom: 1px solid var(--border);
  }
}
</style>
