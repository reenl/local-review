import { mount, flushPromises } from '@vue/test-utils';
import { afterEach, expect, it, vi } from 'vitest';
import App from '../src/App.vue';
import {
  DiffVersion,
  Side,
  WriteLineComment,
  LineComment,
  ReviewComments,
  Judgment,
  JudgmentKind,
} from '../src/gen/review.v1';
import { FakeSocket } from './fakeSocket';

const version = {
  number: 1,
  base_oid: 'base',
  head_oid: 'head',
  merge_base_oid: 'merge',
  files: [
    {
      path: 'src/plan.rs',
      base_text: 'old\n',
      head_text: '    new\n',
      hunks: [
        {
          old_start: 1,
          new_start: 1,
          rows: [
            { old_line: 1, side: Side.BASE, text: 'old' },
            { new_line: 1, side: Side.HEAD, text: '    new' },
          ],
        },
      ],
    },
  ],
};

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it('captures a Line comment on the selected Side before asking the agent to fix it', async () => {
  const requests: WriteLineComment[] = [];
  const judgments: Judgment[] = [];
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      let body: Uint8Array;
      if (url.startsWith('/api/diff-version')) body = DiffVersion.encode(version).finish();
      else if (url === '/api/review-comment' && init?.method === 'POST') {
        const request = WriteLineComment.decode(new Uint8Array(init.body as Uint8Array));
        requests.push(request);
        body = LineComment.encode({ ...request, quoted_text: 'old\n' }).finish();
      } else if (url === '/api/judgment') {
        judgments.push(Judgment.decode(new Uint8Array(init?.body as Uint8Array)));
        body = new Uint8Array();
      } else body = ReviewComments.encode({ line_comments: [] }).finish();
      return {
        ok: true,
        status: 200,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = mount(App);
  await flushPromises();
  expect(wrapper.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeDefined();
  await wrapper
    .get('button[aria-label="Write Line comment on Base line 1 in src/plan.rs"]')
    .trigger('click');
  await wrapper.get('textarea').setValue('Keep the original behavior.');
  await wrapper.get('form').trigger('submit');
  await flushPromises();
  expect(requests).toEqual([
    {
      diff_version: 1,
      anchor: { path: 'src/plan.rs', side: Side.BASE, start_line: 1, end_line: 1 },
      body: 'Keep the original behavior.',
    },
  ]);
  expect(wrapper.text()).toContain('Keep the original behavior.');
  expect(wrapper.text()).toContain('Base line 1');
  await wrapper.get('[data-action="fix-review-comments"]').trigger('click');
  await flushPromises();
  expect(judgments).toEqual([{ kind: JudgmentKind.FIX_REVIEW_COMMENTS }]);
  expect(wrapper.text()).toContain('Review sent to your agent');
  wrapper.unmount();
});

it('keeps unsaved feedback when capture fails and prevents finishing the Review', async () => {
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (init?.method === 'POST')
        throw new Error('Connection lost. Your Line comment was not saved.');
      const body = url.startsWith('/api/diff-version')
        ? DiffVersion.encode(version).finish()
        : ReviewComments.encode({ line_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = mount(App);
  await flushPromises();
  await wrapper
    .get('button[aria-label="Write Line comment on Head line 1 in src/plan.rs"]')
    .trigger('click');
  await wrapper.get('textarea').setValue('Do not lose this feedback.');
  await wrapper.get('form').trigger('submit');
  await flushPromises();
  expect(wrapper.get('[role="alert"]').text()).toContain('Connection lost');
  expect((wrapper.get('textarea').element as HTMLTextAreaElement).value).toBe(
    'Do not lose this feedback.',
  );
  expect(wrapper.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeDefined();
  expect(wrapper.text()).not.toContain('Review sent to your agent');
  wrapper.unmount();
});

it('restores saved Review comments when the page is reopened', async () => {
  const saved = {
    diff_version: 1,
    anchor: { path: 'src/plan.rs', side: Side.HEAD, start_line: 1, end_line: 1 },
    body: 'Saved before reopening.',
    quoted_text: '    new\n',
  };
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const body = url.startsWith('/api/diff-version')
        ? DiffVersion.encode(version).finish()
        : ReviewComments.encode({ line_comments: [saved] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = mount(App);
  await flushPromises();
  expect(wrapper.text()).toContain('Saved before reopening.');
  expect(wrapper.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeUndefined();
  wrapper.unmount();
});

it('reconnects a dropped socket without discarding the draft', async () => {
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const body = url.startsWith('/api/diff-version')
        ? DiffVersion.encode(version).finish()
        : ReviewComments.encode({ line_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = mount(App);
  await flushPromises();
  await wrapper
    .get('button[aria-label="Write Line comment on Head line 1 in src/plan.rs"]')
    .trigger('click');
  await wrapper.get('textarea').setValue('Still writing.');
  const count = FakeSocket.opened.length;
  const socket = FakeSocket.opened.at(-1);
  if (!socket) throw new Error('Review socket never opened');
  vi.useFakeTimers();
  socket.disconnect();
  await vi.advanceTimersByTimeAsync(500);
  expect(FakeSocket.opened.length).toBe(count + 1);
  expect((wrapper.get('textarea').element as HTMLTextAreaElement).value).toBe('Still writing.');
  wrapper.unmount();
});
