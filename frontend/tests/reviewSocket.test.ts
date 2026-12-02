import { beforeEach, describe, expect, it, vi } from 'vitest';
import { DiffVersionOffer } from '../src/gen/review.v1';
import { MAX_PUSHED_MESSAGE_BYTES, openReviewSocket } from '../src/reviewSocket';

const opened: FakeSocket[] = [];

class FakeSocket {
  binaryType = '';
  closed: number[] = [];
  private readonly handlers = new Map<string, (event: { data: ArrayBuffer | string }) => void>();

  constructor() {
    opened.push(this);
  }

  addEventListener(type: string, handler: (event: { data: ArrayBuffer | string }) => void) {
    this.handlers.set(type, handler);
  }

  close(code: number) {
    this.closed.push(code);
  }

  push(data: ArrayBuffer | string) {
    this.handlers.get('message')?.({ data });
  }
}

const frame = (bytes: Uint8Array): ArrayBuffer => {
  const buffer = new ArrayBuffer(bytes.length);
  new Uint8Array(buffer).set(bytes);
  return buffer;
};

const lastOpened = (): FakeSocket => {
  const socket = opened.at(-1);
  if (!socket) {
    throw new Error('the Review session socket was never opened');
  }
  return socket;
};

describe('the Review session socket', () => {
  beforeEach(() => {
    opened.length = 0;
    vi.stubGlobal('WebSocket', FakeSocket);
  });

  it('asks for the pushed frames as bytes', () => {
    openReviewSocket(() => undefined);
    expect(lastOpened().binaryType).toBe('arraybuffer');
  });

  it('decodes the offer of a newer Diff version', () => {
    const offers: number[] = [];
    openReviewSocket((offer) => offers.push(offer.number));
    lastOpened().push(frame(DiffVersionOffer.encode({ number: 4 }).finish()));
    expect(offers).toEqual([4]);
  });

  it('refuses a frame larger than the Review session may push', () => {
    const offers: number[] = [];
    openReviewSocket((offer) => offers.push(offer.number));
    lastOpened().push(frame(new Uint8Array(MAX_PUSHED_MESSAGE_BYTES + 1)));
    expect(offers).toEqual([]);
    expect(lastOpened().closed).toEqual([1009]);
  });
});
