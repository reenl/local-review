<script setup lang="ts">
import type { FileNode } from './FileTree.vue';

defineProps<{ nodes: FileNode[]; selectedPath: string | null }>();
const emit = defineEmits<{ select: [index: number] }>();
</script>

<template>
  <ul class="file-tree">
    <li
      v-for="node in nodes"
      :key="node.index === null ? `${node.path}/` : node.path"
      :data-file="node.path"
    >
      <details v-if="node.index === null" open>
        <summary :title="node.path">
          <span class="tree-chevron" aria-hidden="true">›</span>
          <svg class="tree-icon" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
            <path d="M1 3a1 1 0 0 1 1-1h4l2 2h6a1 1 0 0 1 1 1v1H1V3Zm0 4h14l-1 6H2L1 7Z" />
          </svg>
          <span class="tree-name">{{ node.name }}</span>
        </summary>
        <FileTreeBranch
          :nodes="node.children"
          :selected-path="selectedPath"
          @select="emit('select', $event)"
        />
      </details>
      <button
        v-else
        type="button"
        :title="node.path"
        :aria-current="selectedPath === node.path ? 'location' : undefined"
        @click="emit('select', node.index)"
      >
        <svg
          class="tree-icon"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          aria-hidden="true"
        >
          <path d="M3 1.5h6l4 4v9H3zM9 1.5v4h4" />
        </svg>
        <span class="tree-name">{{ node.name }}</span>
      </button>
    </li>
  </ul>
</template>
