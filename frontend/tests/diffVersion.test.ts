import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fetchDiffVersion } from '../src/api/diffVersion';
import { DiffVersion } from '../src/gen/review.v1';

const requestedUrls = vi.hoisted(() => [] as string[]);

function answer(body: Uint8Array, contentType: string, status: number): void {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      requestedUrls.push(url);
      return {
        ok: status === 200,
        status,
        headers: { get: (_name: string) => contentType },
        arrayBuffer: async () =>
          body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength),
      };
    }),
  );
}

function protobufVersion(number: number): Uint8Array {
  return DiffVersion.encode({
    number,
    base_ref: 'main',
    head_ref: 'feature',
    base_guess: undefined,
    base_oid: 'test-base-oid',
    head_oid: 'test-head-oid',
    merge_base_oid: 'test-merge-base-oid',
    files: [],
  }).finish();
}

describe('the Review session protobuf API', () => {
  beforeEach(() => {
    requestedUrls.length = 0;
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('asks for the Diff version the selector names', async () => {
    answer(protobufVersion(3), 'application/x-protobuf', 200);

    const version = await fetchDiffVersion(3);

    expect(requestedUrls).toEqual(['/api/diff-version/3']);
    expect(version.number).toBe(3);
  });

  it('asks for the latest Diff version by name', async () => {
    answer(protobufVersion(1), 'application/x-protobuf', 200);

    await fetchDiffVersion('latest');

    expect(requestedUrls).toEqual(['/api/diff-version/latest']);
  });

  it('refuses an answer that is not a Diff version', async () => {
    answer(new TextEncoder().encode('<!doctype html>\n<html lang="en">\n'), 'text/html', 200);

    await expect(fetchDiffVersion('latest')).rejects.toThrow('answered as text/html');
  });

  it('refuses a selector the Review session does not know', async () => {
    answer(new Uint8Array(), 'application/x-protobuf', 404);

    await expect(fetchDiffVersion(0)).rejects.toThrow('answered 404 for 0');
  });
});
