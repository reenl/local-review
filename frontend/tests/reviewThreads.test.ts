import { afterEach, expect, it, vi } from 'vitest';
import { flushPromises } from '@vue/test-utils';
import { mountReviewPage } from './reviewPage';
import { FakeSocket } from './fakeSocket';
import {
  DiffVersion,
  LineComment,
  ReviewComments,
  ReviewThread,
  ReviewThreadResolution,
  Side,
  WriteReviewReply,
} from '../src/gen/review.v1';

function serveThread() {
  let thread: ReviewThread = { id: 1, author: 'User', replies: [], resolved: false };
  let failReply = false;
  const requests: string[] = [];
  const anchor = { path: 'src/plan.rs', side: Side.HEAD, start_line: 1, end_line: 1 };
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
    let body: Uint8Array;
    if (url.startsWith('/api/diff-version'))
      body = DiffVersion.encode({
        number: 1,
        base_ref: 'main',
        head_ref: 'feature',
        base_oid: 'base',
        head_oid: 'head',
        merge_base_oid: 'base',
        base_guess: undefined,
        files: [
          {
            path: anchor.path,
            old_path: undefined,
            base_text: 'old\n',
            head_text: 'new\n',
            context_gaps: [],
            hunks: [
              {
                old_start: 1,
                new_start: 1,
                rows: [{ old_line: undefined, new_line: 1, side: Side.HEAD, text: 'new' }],
              },
            ],
          },
        ],
      }).finish();
    else if (url.endsWith('/reply')) {
      requests.push('reply');
      if (failReply) return { ok: false, text: async () => 'Reply could not be saved.' };
      const request = WriteReviewReply.decode(new Uint8Array(init?.body as Uint8Array));
      thread = {
        ...thread,
        replies: [...thread.replies, { author: 'User', body: request.body.trim() }],
      };
      body = ReviewThread.encode(thread).finish();
    } else if (url.endsWith('/resolution')) {
      const request = ReviewThreadResolution.decode(new Uint8Array(init?.body as Uint8Array));
      requests.push(request.resolved ? 'resolve' : 'reopen');
      thread = { ...thread, resolved: request.resolved };
      body = ReviewThread.encode(thread).finish();
    } else if (url === '/api/judgment') {
      requests.push('judgment');
      body = new Uint8Array();
    } else {
      const saved: LineComment = {
        diff_version: 1,
        anchor,
        body: 'Keep this behavior.',
        quoted_text: 'new\n',
        display: { diff_version: 1, anchor, outdated: false },
        thread,
      };
      body = ReviewComments.encode({ line_comments: [saved], generic_comments: [] }).finish();
    }
    return {
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () => new Uint8Array(body).buffer,
    };
  });
  return {
    requests,
    failReplies: () => {
      failReply = true;
    },
    allowReplies: () => {
      failReply = false;
    },
  };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

it('keeps User replies and resolution in a collapsible thread across layouts and sidebar views', async () => {
  const server = serveThread();
  const page = await mountReviewPage();
  let card = page.get('.diff-version .review-thread');
  expect(card.get('.thread-header').text()).toBe('Comment on line 1');
  expect(card.get('.thread-author').text()).toContain('User');
  await card.get('.thread-header').trigger('click');
  expect(card.get('.thread-header').attributes('aria-expanded')).toBe('false');
  await card.get('.thread-header').trigger('click');
  await card.get('textarea').setValue('The behavior is preserved.');
  await page.get('[data-layout="unified"]').trigger('click');
  card = page.get('.diff-version .review-thread');
  expect((card.get('textarea').element as HTMLTextAreaElement).value).toBe(
    'The behavior is preserved.',
  );
  await card.get('form').trigger('submit');
  await flushPromises();
  expect(card.get('.thread-reply').text()).toContain('User');
  expect(card.get('.thread-reply').text()).toContain('The behavior is preserved.');
  await card.get('textarea').setValue('Ready to resolve.');
  await card.get('[data-action="resolve-thread"]').trigger('click');
  await flushPromises();
  expect(server.requests).toEqual(['reply', 'reply', 'resolve']);
  expect(card.get('.thread-header').text()).toContain('Resolved');
  expect(card.get('.thread-header').attributes('aria-expanded')).toBe('false');
  expect(page.get('[data-action="fix-review-comments"]').attributes('disabled')).toBeDefined();
  await card.get('.thread-header').trigger('click');
  await card.get('[data-action="reopen-thread"]').trigger('click');
  await flushPromises();
  expect(card.get('.thread-header').text()).not.toContain('Resolved');
  expect(card.findAll('.thread-reply')).toHaveLength(2);
  await page.get('[aria-label="Show review sidebar"]').trigger('click');
  expect(page.get('#review-sidebar').text()).toContain('Ready to resolve.');
  expect(page.get('#review-sidebar .thread-header').attributes('aria-expanded')).toBe('true');
  await page.get('[data-action="approve"]').trigger('click');
  await flushPromises();
  expect(server.requests.at(-1)).toBe('judgment');
  expect(page.find('textarea').exists()).toBe(false);
  expect(page.find('[data-action="resolve-thread"]').exists()).toBe(false);
  expect(page.get('.review-complete').attributes('title')).toBe('Review approved');
  page.unmount();
});

it('keeps a failed Reply draft and exposes the error without resolving the thread', async () => {
  const server = serveThread();
  server.failReplies();
  const page = await mountReviewPage();
  const card = page.get('.diff-version .review-thread');
  await card.get('textarea').setValue('Do not lose this reply.');
  await card.get('[data-action="resolve-thread"]').trigger('click');
  await flushPromises();
  expect(server.requests).toEqual(['reply']);
  expect(card.get('[role="alert"]').text()).toBe('Reply could not be saved.');
  expect((card.get('textarea').element as HTMLTextAreaElement).value).toBe(
    'Do not lose this reply.',
  );
  expect(card.get('.thread-header').text()).not.toContain('Resolved');
  const unload = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(unload);
  expect(unload.defaultPrevented).toBe(true);
  await page.get('[data-action="approve"]').trigger('click');
  await flushPromises();
  expect(server.requests).toEqual(['reply', 'reply']);
  expect(page.find('.review-complete').exists()).toBe(false);
  expect((card.get('textarea').element as HTMLTextAreaElement).value).toBe(
    'Do not lose this reply.',
  );
  server.allowReplies();
  await page.get('[data-action="approve"]').trigger('click');
  await flushPromises();
  expect(server.requests).toEqual(['reply', 'reply', 'reply', 'judgment']);
  expect(card.get('.thread-reply').text()).toContain('Do not lose this reply.');
  expect(card.find('[role="alert"]').exists()).toBe(false);
  expect(page.find('textarea').exists()).toBe(false);
  page.unmount();
});
