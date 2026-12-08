import {
  GenericComment,
  Judgment,
  JudgmentKind,
  LineComment,
  ReviewComments,
  WriteLineComment,
} from '../gen/review.v1';

const PROTOBUF = 'application/x-protobuf';

async function answer(url: string, body?: Uint8Array): Promise<Uint8Array> {
  const response = await fetch(
    url,
    body === undefined
      ? undefined
      : {
          method: 'POST',
          headers: { 'content-type': PROTOBUF },
          body: new Uint8Array(body),
        },
  );
  if (!response.ok) {
    const detail = await response.text();
    throw new Error(detail || `The Review session answered ${response.status}.`);
  }
  if (response.headers.get('content-type') !== PROTOBUF) {
    throw new Error('The Review session returned an unreadable answer.');
  }
  return new Uint8Array(await response.arrayBuffer());
}

export async function fetchReviewComments(version: number): Promise<ReviewComments> {
  return ReviewComments.decode(await answer(`/api/review-comment/${version}`));
}

export async function writeLineComment(request: WriteLineComment): Promise<LineComment> {
  return LineComment.decode(
    await answer('/api/review-comment', WriteLineComment.encode(request).finish()),
  );
}

export async function takeJudgment(kind: JudgmentKind, diff_version?: number): Promise<void> {
  await answer('/api/judgment', Judgment.encode({ kind, diff_version }).finish());
}

export async function writeGenericComment(request: GenericComment): Promise<GenericComment> {
  return GenericComment.decode(
    await answer('/api/generic-comment', GenericComment.encode(request).finish()),
  );
}
