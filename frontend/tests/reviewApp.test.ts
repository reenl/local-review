import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, nextTick } from 'vue';
import App from '../src/App.vue';
import { DiffVersion, DiffVersionOffer, ReviewComments, Side } from '../src/gen/review.v1';
import type { VersionSelector } from '../src/api/diffVersion';
import { FakeSocket, lastOpenedSocket, socketFrame } from './fakeSocket';

const requested = vi.hoisted(() => ({ selectors: [] as VersionSelector[] }));

vi.mock('../src/api/diffVersion', () => {
  const versionAt = (number: number): DiffVersion => ({
    number,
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

function mountReviewPage(): HTMLElement {
  const host = document.createElement('div');
  document.body.append(host);
  createApp(App).mount(host);
  return host;
}

async function openReviewPage(): Promise<HTMLElement> {
  const host = mountReviewPage();
  await vi.waitFor(() => expect(host.textContent).toContain('notes/version-1.md'));
  return host;
}

describe('the page a Review session opens', () => {
  beforeEach(() => {
    FakeSocket.opened.length = 0;
    requested.selectors.length = 0;
    document.body.innerHTML = '';
    vi.stubGlobal('WebSocket', FakeSocket);
    vi.stubGlobal('fetch', async () => ({
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () => ReviewComments.encode({ line_comments: [] }).finish().buffer,
    }));
  });

  it('shows the Diff version it fetched from the Review session', async () => {
    const host = await openReviewPage();
    expect(requested.selectors).toEqual(['latest']);
    expect(host.textContent).toContain('line 1');
  });

  it('banners a newer Diff version and never redraws what it shows', async () => {
    const host = await openReviewPage();

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));
    await nextTick();

    expect(host.textContent).toContain('A newer Diff version is available: 2');
    expect(host.textContent).toContain('notes/version-1.md');
    expect(host.textContent).not.toContain('notes/version-2.md');
    expect(requested.selectors).toEqual(['latest']);
  });

  it('banners nothing when the offer is the Diff version it already shows', async () => {
    const host = await openReviewPage();

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 1 }).finish()));
    await nextTick();

    expect(host.textContent).not.toContain('newer Diff version');
    expect(requested.selectors).toEqual(['latest']);
  });
});
