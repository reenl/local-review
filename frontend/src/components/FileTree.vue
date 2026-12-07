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
    <label class="file-filter">
      <span class="visually-hidden">Filter changed files</span>
      <input v-model="filter" type="search" placeholder="Filter files…" />
    </label>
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
  position: sticky;
  top: calc(var(--header-height) + 1rem);
  max-height: calc(100dvh - var(--header-height) - 2rem);
  overflow: auto;
  padding-right: 1rem;
  border-right: 1px solid var(--border);
  scrollbar-width: thin;
}
.file-filter {
  margin-bottom: 1rem;
}
.file-filter input {
  width: 100%;
  min-width: 0;
  padding: 0.55rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  color: var(--text);
  font: inherit;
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
