import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { OpenReviewClient, ReviewClient } from '../src/gen/review.v1';
import { openReviewClient } from '../src/api/reviewClient';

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
