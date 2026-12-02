import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp } from 'vue';
import App from '../src/App.vue';
import { DiffVersion, DiffVersionOffer, Side } from '../src/gen/review.v1';
import { FakeSocket, lastOpenedSocket, socketFrame } from './fakeSocket';

const requested = vi.hoisted(() => ({ selectors: [] as string[] }));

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
    fetchDiffVersion: async (selector: string) => {
      requested.selectors.push(selector);
      return versionAt(selector === 'latest' ? 1 : Number(selector));
    },
  };
});

function mountReviewPage(): HTMLElement {
  const host = document.createElement('div');
  document.body.append(host);
  createApp(App).mount(host);
  return host;
}

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 20));
}

describe('the page a Review session opens', () => {
  beforeEach(() => {
    FakeSocket.opened.length = 0;
    requested.selectors.length = 0;
    document.body.innerHTML = '';
    vi.stubGlobal('WebSocket', FakeSocket);
  });

  it('shows the Diff version it fetched from the Review session', async () => {
    const host = mountReviewPage();
    await vi.waitFor(() => expect(host.textContent).toContain('notes/version-1.md'));
    expect(requested.selectors).toEqual(['latest']);
  });

  it('moves to the Diff version the Review session offers', async () => {
    const host = mountReviewPage();
    await vi.waitFor(() => expect(host.textContent).toContain('notes/version-1.md'));

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 2 }).finish()));

    await vi.waitFor(() => expect(host.textContent).toContain('notes/version-2.md'));
    expect(host.textContent).toContain('Diff version 2');
    expect(requested.selectors).toEqual(['latest', '2']);
  });

  it('ignores an offer for the Diff version it already shows', async () => {
    const host = mountReviewPage();
    await vi.waitFor(() => expect(host.textContent).toContain('notes/version-1.md'));

    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 1 }).finish()));
    await settled();

    expect(requested.selectors).toEqual(['latest']);
    expect(host.textContent).not.toContain('Diff version 1');
  });
});
