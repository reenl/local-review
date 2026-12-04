import tsParser from '@typescript-eslint/parser';
import tsPlugin from '@typescript-eslint/eslint-plugin';
import vue from 'eslint-plugin-vue';
import vueParser from 'vue-eslint-parser';
import { noSourceComments } from './eslint/no-source-comments.mjs';

const local = { rules: { 'no-source-comments': noSourceComments } };

export default [
  { ignores: ['dist/**', 'node_modules/**', 'src/gen/**'] },
  {
    files: ['**/*.mjs', '**/*.ts'],
    languageOptions: {
      parser: tsParser,
      parserOptions: { ecmaVersion: 'latest', sourceType: 'module' },
    },
    plugins: { '@typescript-eslint': tsPlugin, local },
    rules: {
      '@typescript-eslint/no-explicit-any': 'error',
      'local/no-source-comments': 'error',
      'no-console': 'error',
      'no-var': 'error',
      'prefer-const': 'error',
    },
  },
  {
    files: ['**/*.vue'],
    languageOptions: {
      parser: vueParser,
      parserOptions: {
        ecmaVersion: 'latest',
        extraFileExtensions: ['.vue'],
        parser: tsParser,
        sourceType: 'module',
      },
    },
    plugins: { '@typescript-eslint': tsPlugin, local, vue },
    rules: {
      ...vue.configs['flat/base'].rules,
      '@typescript-eslint/no-explicit-any': 'error',
      'local/no-source-comments': 'error',
      'no-console': 'error',
    },
  },
];
