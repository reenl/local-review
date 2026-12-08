import { flushPromises } from '@vue/test-utils';
import { afterEach, expect, it, vi } from 'vitest';
import { mountReviewPage } from './reviewPage';
import {
  DiffVersion,
  GenericComment,
  Side,
  WriteLineComment,
  LineComment,
  ReviewComments,
  Judgment,
  JudgmentKind,
} from '../src/gen/review.v1';
import { FakeSocket } from './fakeSocket';

vi.mock('../src/api/reviewClient', () => ({
  openReviewClient: async () => ({ id: 'tab-1', accepted_version: 1 }),
}));

const version = {
  number: 1,
  base_ref: 'main',
  head_ref: 'feature',
  base_guess: undefined,
  base_oid: 'base',
  head_oid: 'head',
  merge_base_oid: 'merge',
  files: [
    {
      path: 'src/plan.rs',
      context_gaps: [],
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
        body = LineComment.encode({
          ...request,
          quoted_text: 'old\n',
          thread: undefined,
          display: undefined,
        }).finish();
      } else if (url === '/api/judgment') {
        judgments.push(Judgment.decode(new Uint8Array(init?.body as Uint8Array)));
        body = new Uint8Array();
      } else body = ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish();
      return {
        ok: true,
        status: 200,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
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
  const baseRow = wrapper.get('.row[data-side="Base"]');
  const lineComment = baseRow.element.nextElementSibling;
  expect(lineComment?.classList.contains('line-comment')).toBe(true);
  expect(lineComment?.textContent).toContain('Keep the original behavior.');
  expect(lineComment?.textContent).not.toContain('Base line');
  expect(lineComment?.textContent).not.toContain('Saved');
  expect(lineComment?.textContent).not.toContain('Diff version');
  const diff = wrapper.get('.diff-version').element;
  const hunk = wrapper.get('.hunk').element;
  hunk.scrollLeft = 120;
  await wrapper.get('.review-toggle').trigger('click');
  await wrapper.get('[data-action="fix-review-comments"]').trigger('click');
  await flushPromises();
  expect(judgments).toEqual([{ kind: JudgmentKind.FIX_REVIEW_COMMENTS, diff_version: 1 }]);
  expect(wrapper.get('[role="status"]').text()).toBe('Review complete');
  expect(wrapper.get('[role="status"]').attributes('title')).toBe('Fix review comments requested');
  expect(wrapper.find('#review-panel').exists()).toBe(false);
  expect(wrapper.find('button.review-toggle').exists()).toBe(false);
  expect(wrapper.get('.diff-version').element).toBe(diff);
  expect(wrapper.get('.hunk').element.scrollLeft).toBe(120);
  expect(wrapper.get('.line-comment').element).toBe(lineComment);
  expect(wrapper.find('textarea').exists()).toBe(false);
  expect(wrapper.find('[data-action="fix-review-comments"]').exists()).toBe(false);
  expect(wrapper.find('[data-action="approve"]').exists()).toBe(false);
  expect(wrapper.get('.line-number').attributes('disabled')).toBeDefined();
  await wrapper.get('.line-number').trigger('click');
  expect(wrapper.find('.inline-editor').exists()).toBe(false);
  wrapper.unmount();
});

it('keeps the draft and takes no Judgment if saving during finish fails', async () => {
  const judgments: string[] = [];
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/judgment') judgments.push(url);
      if (init?.method === 'POST')
        throw new Error('Connection lost. Your Line comment was not saved.');
      const body = url.startsWith('/api/diff-version')
        ? DiffVersion.encode(version).finish()
        : ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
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
  expect(wrapper.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeUndefined();
  await wrapper.get('.review-toggle').trigger('click');
  await wrapper.get('[data-action="fix-review-comments"]').trigger('click');
  await flushPromises();
  expect(judgments).toEqual([]);
  expect((wrapper.get('textarea').element as HTMLTextAreaElement).value).toBe(
    'Do not lose this feedback.',
  );
  expect(wrapper.find('[role="status"]').exists()).toBe(false);
  wrapper.unmount();
});

it('restores saved Review comments when the page is reopened', async () => {
  const saved = {
    diff_version: 1,
    anchor: { path: 'src/plan.rs', side: Side.HEAD, start_line: 1, end_line: 1 },
    body: 'Saved before reopening.',
    quoted_text: '    new\n',
    thread: undefined,
    display: undefined,
  };
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const body = url.startsWith('/api/diff-version')
        ? DiffVersion.encode(version).finish()
        : ReviewComments.encode({ line_comments: [saved], generic_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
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
        : ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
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

it.each(['', 'Additional feedback.'])(
  'finishes with an open draft containing "%s"',
  async (draft) => {
    const actions: string[] = [];
    const saved = {
      diff_version: 1,
      anchor: { path: 'src/plan.rs', side: Side.HEAD, start_line: 1, end_line: 1 },
      body: 'Already saved.',
      quoted_text: '    new\n',
      thread: undefined,
      display: undefined,
    };
    vi.stubGlobal('WebSocket', FakeSocket);
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init?: RequestInit) => {
        let body: Uint8Array;
        if (url.startsWith('/api/diff-version')) body = DiffVersion.encode(version).finish();
        else if (url === '/api/review-comment' && init?.method === 'POST') {
          const request = WriteLineComment.decode(new Uint8Array(init.body as Uint8Array));
          actions.push(request.body);
          body = LineComment.encode({
            ...request,
            quoted_text: 'old\n',
            thread: undefined,
            display: undefined,
          }).finish();
        } else if (url === '/api/judgment') {
          actions.push('Fix review comments');
          body = new Uint8Array();
        } else
          body = ReviewComments.encode({ line_comments: [saved], generic_comments: [] }).finish();
        return {
          ok: true,
          headers: { get: () => 'application/x-protobuf' },
          arrayBuffer: async () =>
            body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
        };
      }),
    );
    const wrapper = await mountReviewPage();
    await flushPromises();
    await wrapper
      .get('button[aria-label="Write Line comment on Base line 1 in src/plan.rs"]')
      .trigger('click');
    expect(
      wrapper.get('.inline-editor').element.previousElementSibling?.classList.contains('row'),
    ).toBe(true);
    await wrapper.get('textarea').setValue(draft);
    expect(
      wrapper.get('[data-action="fix-review-comments"]').attributes('disabled'),
    ).toBeUndefined();
    await wrapper.get('.review-toggle').trigger('click');
    await wrapper.get('[data-action="fix-review-comments"]').trigger('click');
    await flushPromises();
    expect(actions).toEqual(
      draft === '' ? ['Fix review comments'] : [draft, 'Fix review comments'],
    );
    expect(wrapper.get('[role="status"]').text()).toBe('Review complete');
    expect(wrapper.get('[role="status"]').attributes('title')).toBe(
      'Fix review comments requested',
    );
    wrapper.unmount();
  },
);

it('approves with no Review comments', async () => {
  const judgments: Judgment[] = [];
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      let body: Uint8Array;
      if (url.startsWith('/api/diff-version')) body = DiffVersion.encode(version).finish();
      else if (url === '/api/judgment') {
        judgments.push(Judgment.decode(new Uint8Array(init?.body as Uint8Array)));
        body = new Uint8Array();
      } else body = ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
  await flushPromises();
  const diff = wrapper.get('.diff-version').element;
  const file = wrapper.get('.file').element;
  const scrollIntoView = vi.fn();
  Object.defineProperty(file, 'scrollIntoView', { value: scrollIntoView, configurable: true });
  document.body.appendChild(wrapper.element);
  const socket = FakeSocket.opened.at(-1);
  if (!socket) throw new Error('Review socket never opened');
  const openedCount = FakeSocket.opened.length;
  vi.useFakeTimers();
  socket.disconnect();
  expect(wrapper.get('[data-action="approve"]').attributes('disabled')).toBeUndefined();
  await wrapper.get('.review-toggle').trigger('click');
  await wrapper.get('[data-action="approve"]').trigger('click');
  await flushPromises();
  expect(judgments).toEqual([{ kind: JudgmentKind.APPROVE, diff_version: 1 }]);
  expect(wrapper.get('[role="status"]').text()).toBe('Review complete');
  expect(wrapper.get('[role="status"]').attributes('title')).toBe('Review approved');
  expect(wrapper.find('#review-panel').exists()).toBe(false);
  expect(wrapper.find('button.review-toggle').exists()).toBe(false);
  expect(wrapper.get('.diff-version').element).toBe(diff);
  expect(wrapper.find('[data-action="approve"]').exists()).toBe(false);
  expect(wrapper.find('textarea').exists()).toBe(false);
  expect(wrapper.get('.line-number').attributes('disabled')).toBeDefined();
  expect(wrapper.get('.files button').attributes('disabled')).toBeUndefined();
  await wrapper.get('.files button').trigger('click');
  expect(scrollIntoView).toHaveBeenCalledWith({ block: 'start' });
  await vi.advanceTimersByTimeAsync(1000);
  expect(FakeSocket.opened.length).toBe(openedCount);
  expect(socket.closed).toContain(1000);
  wrapper.unmount();
});

it('sends a Generic comment draft with Fix review comments without selecting a line', async () => {
  const actions: string[] = [];
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      let body: Uint8Array;
      if (url.startsWith('/api/diff-version')) body = DiffVersion.encode(version).finish();
      else if (url === '/api/generic-comment') {
        const captured = GenericComment.decode(new Uint8Array(init?.body as Uint8Array));
        actions.push(captured.body);
        body = GenericComment.encode(captured).finish();
      } else if (url === '/api/judgment') {
        actions.push('Fix review comments');
        body = new Uint8Array();
      } else body = ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish();
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
  const wrapper = await mountReviewPage();
  await wrapper.get('.review-toggle').trigger('click');
  await wrapper.get('#generic-comment').setValue('Explain the overall approach.');
  expect(wrapper.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeUndefined();
  await wrapper.get('[data-action="fix-review-comments"]').trigger('click');
  await flushPromises();
  expect(actions).toEqual(['Explain the overall approach.', 'Fix review comments']);
  expect(wrapper.get('[role="status"]').text()).toBe('Review complete');
  expect(wrapper.get('[role="status"]').attributes('title')).toBe('Fix review comments requested');
  expect(wrapper.get('.generic-comment').text()).toContain('Explain the overall approach.');
  expect(wrapper.find('#generic-comment').exists()).toBe(false);
  wrapper.unmount();
});
