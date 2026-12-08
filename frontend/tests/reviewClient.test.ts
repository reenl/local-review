import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { AcceptDiffVersion, OpenReviewClient, ReviewClient } from '../src/gen/review.v1';
import { acceptDiffVersion, openReviewClient } from '../src/api/reviewClient';

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.unstubAllGlobals());

it('restores the accepted Diff version on reload while opening a distinct client', async () => {
  const requests: OpenReviewClient[] = [];
  vi.stubGlobal('fetch', async (_url: string, init: RequestInit) => {
    requests.push(OpenReviewClient.decode(new Uint8Array(init.body as Uint8Array)));
    const body = ReviewClient.encode({ id: String(requests.length), accepted_version: 4 }).finish();
    return {
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () => body.buffer,
    };
  });
  expect(await openReviewClient()).toEqual({ id: '1', accepted_version: 4 });
  expect(await openReviewClient()).toEqual({ id: '2', accepted_version: 4 });
  expect(requests).toEqual([{ accepted_version: undefined }, { accepted_version: 4 }]);
});

it('opens a Review without tab storage when the browser refuses it', async () => {
  vi.stubGlobal('sessionStorage', {
    getItem: () => {
      throw new Error('disabled');
    },
    setItem: () => {
      throw new Error('disabled');
    },
  });
  vi.stubGlobal('fetch', async (_url: string, init: RequestInit) => {
    expect(OpenReviewClient.decode(new Uint8Array(init.body as Uint8Array))).toEqual({
      accepted_version: undefined,
    });
    return {
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () =>
        ReviewClient.encode({ id: '1', accepted_version: 1 }).finish().buffer,
    };
  });
  expect(await openReviewClient()).toEqual({ id: '1', accepted_version: 1 });
});

it('retains the newly accepted Diff version for the next page reload', async () => {
  const restored: OpenReviewClient[] = [];
  let nextId = 0;
  vi.stubGlobal('fetch', async (url: string, init: RequestInit) => {
    let client: ReviewClient;
    if (url.endsWith('/diff-version')) {
      expect(url).toBe('/api/review-session/client/1/diff-version');
      expect(AcceptDiffVersion.decode(new Uint8Array(init.body as Uint8Array))).toEqual({
        number: 2,
      });
      client = { id: '1', accepted_version: 2 };
    } else {
      const request = OpenReviewClient.decode(new Uint8Array(init.body as Uint8Array));
      restored.push(request);
      client = { id: String(++nextId), accepted_version: request.accepted_version ?? 1 };
    }
    return {
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () => ReviewClient.encode(client).finish().buffer,
    };
  });
  expect(await openReviewClient()).toEqual({ id: '1', accepted_version: 1 });
  expect(await acceptDiffVersion('1', 2)).toEqual({ id: '1', accepted_version: 2 });
  expect(await openReviewClient()).toEqual({ id: '2', accepted_version: 2 });
  expect(restored).toEqual([{ accepted_version: undefined }, { accepted_version: 2 }]);
});

it('keeps the previous accepted version when acceptance fails', async () => {
  sessionStorage.setItem('local-review.accepted-version', '1');
  vi.stubGlobal('fetch', async (url: string, init: RequestInit) => {
    if (url.endsWith('/diff-version')) return { ok: false, text: async () => 'Acceptance failed.' };
    expect(OpenReviewClient.decode(new Uint8Array(init.body as Uint8Array))).toEqual({
      accepted_version: 1,
    });
    return {
      ok: true,
      headers: { get: () => 'application/x-protobuf' },
      arrayBuffer: async () =>
        ReviewClient.encode({ id: '2', accepted_version: 1 }).finish().buffer,
    };
  });
  await expect(acceptDiffVersion('1', 2)).rejects.toThrow('Acceptance failed.');
  expect(await openReviewClient()).toEqual({ id: '2', accepted_version: 1 });
});
