import { AcceptDiffVersion, OpenReviewClient, ReviewClient } from '../gen/review.v1';

const ACCEPTED_VERSION = 'local-review.accepted-version';

function retainedVersion(): number | undefined {
  try {
    const stored = sessionStorage.getItem(ACCEPTED_VERSION);
    const number = Number(stored);
    return Number.isInteger(number) && number > 0 ? number : undefined;
  } catch {
    return undefined;
  }
}

async function updateClient(url: string, body: Uint8Array): Promise<ReviewClient> {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'content-type': 'application/x-protobuf' },
    body: new Uint8Array(body),
  });
  if (!response.ok) throw new Error(await response.text());
  if (response.headers.get('content-type') !== 'application/x-protobuf') {
    throw new Error('The Review session returned an unreadable client.');
  }
  const client = ReviewClient.decode(new Uint8Array(await response.arrayBuffer()));
  try {
    sessionStorage.setItem(ACCEPTED_VERSION, String(client.accepted_version));
  } catch {
    return client;
  }
  return client;
}

export async function openReviewClient(): Promise<ReviewClient> {
  return updateClient(
    '/api/review-session/client',
    OpenReviewClient.encode({ accepted_version: retainedVersion() }).finish(),
  );
}

export async function acceptDiffVersion(id: string, number: number): Promise<ReviewClient> {
  return updateClient(
    `/api/review-session/client/${encodeURIComponent(id)}/diff-version`,
    AcceptDiffVersion.encode({ number }).finish(),
  );
}
