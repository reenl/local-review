import { DiffVersionOffer } from './gen/review.v1';

export const MAX_PUSHED_MESSAGE_BYTES = 64 * 1024;

const MESSAGE_TOO_LARGE = 1009;
const REVIEW_SOCKET_ROUTE = '/api/ws';

export function openReviewSocket(onOffer: (offer: DiffVersionOffer) => void): WebSocket {
  const scheme = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const socket = new WebSocket(`${scheme}//${window.location.host}${REVIEW_SOCKET_ROUTE}`);
  socket.binaryType = 'arraybuffer';
  socket.addEventListener('message', (event: MessageEvent<ArrayBuffer | string>) => {
    const frame = event.data;
    if (typeof frame === 'string' || frame.byteLength > MAX_PUSHED_MESSAGE_BYTES) {
      socket.close(MESSAGE_TOO_LARGE, 'the Review session pushed more than the socket may carry');
      return;
    }
    onOffer(DiffVersionOffer.decode(new Uint8Array(frame)));
  });
  return socket;
}
