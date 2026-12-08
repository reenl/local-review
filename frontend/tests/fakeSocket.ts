export class FakeSocket {
  static opened: FakeSocket[] = [];

  binaryType = '';
  readonly url: string;
  closed: number[] = [];
  private readonly handlers = new Map<string, (event: { data: ArrayBuffer | string }) => void>();

  constructor(url: string) {
    this.url = url;
    FakeSocket.opened.push(this);
  }

  addEventListener(type: string, handler: (event: { data: ArrayBuffer | string }) => void) {
    this.handlers.set(type, handler);
  }

  close(code: number) {
    this.closed.push(code);
  }

  disconnect(): void {
    this.handlers.get('close')?.({ data: '' });
  }

  push(data: ArrayBuffer | string) {
    this.handlers.get('message')?.({ data });
  }
}

export function lastOpenedSocket(): FakeSocket {
  const socket = FakeSocket.opened.at(-1);
  if (!socket) {
    throw new Error('the Review session socket was never opened');
  }
  return socket;
}

export function socketFrame(bytes: Uint8Array): ArrayBuffer {
  const buffer = new ArrayBuffer(bytes.length);
  new Uint8Array(buffer).set(bytes);
  return buffer;
}
