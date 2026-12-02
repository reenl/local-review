import { beforeEach, describe, expect, it, vi } from 'vitest';
import { DiffVersionOffer } from '../src/gen/review.v1';
import { MAX_PUSHED_MESSAGE_BYTES, openReviewSocket } from '../src/reviewSocket';
import { FakeSocket, lastOpenedSocket, socketFrame } from './fakeSocket';

describe('the Review session socket', () => {
  beforeEach(() => {
    FakeSocket.opened.length = 0;
    vi.stubGlobal('WebSocket', FakeSocket);
  });

  it('asks for the pushed frames as bytes', () => {
    openReviewSocket(() => undefined);
    expect(lastOpenedSocket().binaryType).toBe('arraybuffer');
  });

  it('decodes the offer of a newer Diff version', () => {
    const offers: number[] = [];
    openReviewSocket((offer) => offers.push(offer.number));
    lastOpenedSocket().push(socketFrame(DiffVersionOffer.encode({ number: 4 }).finish()));
    expect(offers).toEqual([4]);
  });

  it('refuses a frame larger than the Review session may push', () => {
    const offers: number[] = [];
    openReviewSocket((offer) => offers.push(offer.number));
    lastOpenedSocket().push(socketFrame(new Uint8Array(MAX_PUSHED_MESSAGE_BYTES + 1)));
    expect(offers).toEqual([]);
    expect(lastOpenedSocket().closed).toEqual([1009]);
  });
});
