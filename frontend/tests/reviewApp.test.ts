import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { nextTick } from 'vue';
import { mountReviewPage } from './reviewPage';
import { DiffVersion, DiffVersionOffer, ReviewComments, Side } from '../src/gen/review.v1';
import type { VersionSelector } from '../src/api/diffVersion';
import { FakeSocket, lastOpenedSocket, socketFrame } from './fakeSocket';

const requested = vi.hoisted(() => ({ selectors: [] as VersionSelector[] }));

vi.mock('../src/api/reviewClient', () => ({
  openReviewClient: async () => ({ id: 'tab-1', accepted_version: 1 }),
  acceptDiffVersion: async (id: string, number: number) => ({ id, accepted_version: number }),
}));

vi.mock('../src/api/diffVersion', () => {
  const versionAt = (number: number): DiffVersion =>
    DiffVersion.fromPartial({
      number,
      base_ref: 'main',
      head_ref: 'feature',
      base_guess: 'main fallback',
      base_oid: 'test-base-oid',
      head_oid: 'test-head-oid',
      merge_base_oid: 'test-merge-base-oid',
      files: [
        {
          path: `notes/version-${number}.md`,
          hunks: [
            {
              old_start: 1,
              new_start: 1,
              rows: [{ old_line: 1, new_line: 1, side: Side.HEAD, text: `line ${number}` }],
            },
          ],
          context_gaps: [],
          base_text: '',
          head_text: '',
        },
      ],
    });

  return {
    fetchDiffVersion: async (selector: VersionSelector) => {
      requested.selectors.push(selector);
      return versionAt(selector === 'latest' ? 1 : selector);
    },
  };
});

async function openReviewPage(): Promise<HTMLElement> {
  const wrapper = await mountReviewPage();
  const host = wrapper.element as HTMLElement;
  await vi.waitFor(() => expect(host.textContent).toContain('notes/version-1.md'));
  return host;
}

describe('the page a Review session opens', () => {
  afterEach(() => vi.useRealTimers());
  beforeEach(() => {
    FakeSocket.opened.length = 0;
    requested.selectors.length = 0;
    document.body.innerHTML = '';
    vi.stubGlobal('WebSocket', FakeSocket);
    vi.stubGlobal('fetch', async () => ({
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () =>
        ReviewComments.encode({ line_comments: [], generic_comments: [] }).finish().buffer,
    }));
  });

  it('shows the Diff version it fetched from the Review session', async () => {
    const host = await openReviewPage();
    expect(requested.selectors).toEqual([1]);
    expect(host.textContent).toContain('line 1');
    expect(host.querySelector('[aria-label="Base"] .ref-name')?.textContent).toBe('main');
    expect(host.querySelector('[aria-label="Head"] .ref-name')?.textContent).toBe('feature');
    expect(host.textContent).not.toContain('Merge-base diff:');
    expect(host.querySelector('.review-pair [aria-hidden]')?.textContent).toBe('←');
    expect(host.textContent).toContain('Base guessed from main fallback.');
  });

  it('opens review controls from the header and keeps a draft when the popover closes', async () => {
    const page = await mountReviewPage();
    const diff = page.get('.diff-version').element;
    expect(page.get('.review-toggle').attributes('aria-expanded')).toBe('false');
    expect(page.text()).not.toContain('Local · Offline');
    await page.get('.review-toggle').trigger('click');
    expect(page.get('.review-toggle').attributes('aria-expanded')).toBe('true');
    await page.get('#generic-comment').setValue('Keep this draft.');
    await page.get('[aria-label="Close review"]').trigger('click');
    expect(page.get('.review-toggle').attributes('aria-expanded')).toBe('false');
    await page.get('.review-toggle').trigger('click');
    expect((page.get('#generic-comment').element as HTMLTextAreaElement).value).toBe(
      'Keep this draft.',
    );
    expect(page.get('.diff-version').element).toBe(diff);
    page.unmount();
  });

  it('keeps Base and Head in the header and preserves the file tree when it is hidden', async () => {
    const page = await mountReviewPage();
    expect(page.get('.review-ref[aria-label="Base"] .ref-name').text()).toBe('main');
    expect(page.get('.review-ref[aria-label="Base"] code').text()).toBe('test-base-');
    expect(page.get('.review-ref[aria-label="Head"] .ref-name').text()).toBe('feature');
    expect(page.get('.review-ref[aria-label="Head"] code').text()).toBe('test-head-');
    expect(page.find('.workspace .review-pair').exists()).toBe(false);
    expect(page.find('.topbar .tree-toggle').exists()).toBe(false);
    expect(page.find('.file-content .tree-toggle').exists()).toBe(true);
    expect(page.text()).not.toContain('Changes from the merge base to Head.');
    expect(
      page
        .get('.tree-toggle')
        .element.nextElementSibling?.querySelector('button')
        ?.getAttribute('data-layout'),
    ).toBe('split');
    const code = page.get('.file-content').element;
    const tree = page.get('#file-tree').element;
    await page.get('.file-filter input').setValue('version-1');
    await page.get('.files summary').trigger('click');
    expect((page.get('.files details').element as HTMLDetailsElement).open).toBe(false);
    await page.get('[aria-label="Hide file tree"]').trigger('click');
    expect(page.get('.tree-toggle').attributes('aria-expanded')).toBe('false');
    expect(page.get('#file-tree').attributes('style')).toContain('display: none');
    expect(page.get('.file-content').element).toBe(code);
    await page.get('[aria-label="Show file tree"]').trigger('click');
    expect(page.get('#file-tree').isVisible()).toBe(true);
    expect(page.get('#file-tree').element).toBe(tree);
    expect((page.get('.file-filter input').element as HTMLInputElement).value).toBe('version-1');
    expect((page.get('.files details').element as HTMLDetailsElement).open).toBe(false);
    page.unmount();
  });

  it('offers Reload code in the action bar without redrawing the diff', async () => {
    const host = await openReviewPage();

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    await nextTick();

    expect(host.querySelector('.diff-layout [data-action="reload-code"]')?.textContent).toContain(
      'Reload code',
    );
    expect(host.querySelector('[data-action="decline-version"]')).toBeNull();
    expect(host.textContent).toContain('notes/version-1.md');
    expect(host.textContent).not.toContain('notes/version-2.md');
    expect(requested.selectors).toEqual([1]);
  });

  it('a_newer_diff_version_is_offered_never_drawn until this client accepts it', async () => {
    const first = await mountReviewPage();
    const firstSocket = lastOpenedSocket();
    const second = await mountReviewPage();
    const secondSocket = lastOpenedSocket();
    const original = first.get('.diff-version').element;
    firstSocket.push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    secondSocket.push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    await nextTick();
    expect(first.get('.diff-version').element).toBe(original);
    expect(requested.selectors).toEqual([1, 1]);
    expect(second.get('[data-action="reload-code"]').text()).toContain('Reload code');
    await first.get('[data-action="reload-code"]').trigger('click');
    await vi.waitFor(() => expect(first.text()).toContain('notes/version-2.md'));
    expect(first.find('[data-action="reload-code"]').exists()).toBe(false);
    expect(second.text()).toContain('notes/version-1.md');
    expect(second.find('[data-action="reload-code"]').exists()).toBe(true);
    expect(requested.selectors).toEqual([1, 1, 2]);
    first.unmount();
    second.unmount();
  });

  it('keeps a saved Line comment readable after reloading code that removed its file', async () => {
    vi.stubGlobal('fetch', async () => ({
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () =>
        ReviewComments.encode({
          line_comments: [
            {
              diff_version: 1,
              anchor: { path: 'notes/version-1.md', side: Side.HEAD, start_line: 1, end_line: 1 },
              quoted_text: 'line 1',
              display: undefined,
              body: 'Keep this behavior.',
            },
          ],
          generic_comments: [],
        }).finish().buffer,
    }));
    const page = await mountReviewPage();
    expect(page.get('.line-comment-body').text()).toBe('Keep this behavior.');
    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    await nextTick();
    await page.get('[data-action="reload-code"]').trigger('click');
    await vi.waitFor(() => expect(page.get('.version-number').text()).toBe('Diff version 2'));
    expect(page.text()).toContain('Keep this behavior.');
    const saved = page.get('[aria-label="Review comments"]');
    expect(saved.text()).toContain('notes/version-1.md');
    expect(saved.text()).not.toContain('Head line');
    expect(saved.text()).not.toContain('Diff version');
    expect(page.find('.topbar .sidebar-toggle').exists()).toBe(false);
    expect(
      page.get('.layout-group').element.nextElementSibling?.getAttribute('aria-controls'),
    ).toBe('review-sidebar');
    expect(saved.get('blockquote').text()).toBe('line 1');
    await page.get('[aria-label="Hide review sidebar"]').trigger('click');
    expect(saved.attributes('style')).toContain('display: none');
    await page.get('[aria-label="Show review sidebar"]').trigger('click');
    expect(saved.isVisible()).toBe(true);
    expect(saved.text()).toContain('Keep this behavior.');
    expect(page.get('.review-toggle .count').text()).toBe('1');
    page.unmount();
  });

  it('opens the sidebar when a different Line comment loses its inline location', async () => {
    vi.stubGlobal('fetch', async (url: string) => {
      const number = url.endsWith('/2') ? 2 : 1;
      return {
        ok: true,
        headers: { get: () => 'application/x-protobuf' },
        arrayBuffer: async () =>
          ReviewComments.encode({
            line_comments: [1, 2].map((original) => {
              const anchor = {
                path: `notes/version-${original}.md`,
                side: Side.HEAD,
                start_line: 1,
                end_line: 1,
              };
              return {
                diff_version: 1,
                anchor,
                quoted_text: `line ${original}`,
                body: `Note ${original}`,
                display: {
                  diff_version: number,
                  anchor: original === number ? anchor : undefined,
                  outdated: original !== number,
                },
              };
            }),
            generic_comments: [],
          }).finish().buffer,
      };
    });
    const page = await mountReviewPage();
    await page.get('[aria-label="Hide review sidebar"]').trigger('click');
    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    await nextTick();
    await page.get('[data-action="reload-code"]').trigger('click');
    await vi.waitFor(() => expect(page.get('.version-number').text()).toBe('Diff version 2'));
    expect(page.get('[aria-label="Hide review sidebar"]').attributes('aria-expanded')).toBe('true');
    expect(page.get('.diff-version .line-comment').text()).toContain('Note 2');
    expect(page.get('#review-sidebar').text()).toContain('Note 1');
    page.unmount();
  });

  it('offers no reload when the Diff version is already displayed', async () => {
    const host = await openReviewPage();

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 1 }).finish()));
    await nextTick();

    expect(host.querySelector('[data-action="reload-code"]')).toBeNull();
    expect(requested.selectors).toEqual([1]);
  });

  it('reconnects immediately as the same client without replacing code or drafts', async () => {
    const page = await mountReviewPage();
    await page.get('#generic-comment').setValue('Keep my draft.');
    const diff = page.get('.diff-version').element;
    vi.useFakeTimers();
    const first = lastOpenedSocket();
    first.disconnect();
    await vi.advanceTimersByTimeAsync(0);
    expect(FakeSocket.opened).toHaveLength(2);
    expect(lastOpenedSocket().url).toBe(first.url);
    expect(first.url).toContain('?client=tab-1');
    expect(requested.selectors).toEqual([1]);
    expect(page.get('.diff-version').element).toBe(diff);
    expect((page.get('#generic-comment').element as HTMLTextAreaElement).value).toBe(
      'Keep my draft.',
    );
    lastOpenedSocket().disconnect();
    await vi.advanceTimersByTimeAsync(0);
    expect(FakeSocket.opened).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(500);
    expect(FakeSocket.opened).toHaveLength(3);
    page.unmount();
    await vi.advanceTimersByTimeAsync(1000);
    expect(FakeSocket.opened).toHaveLength(3);
  });
});
