import type { Anchor, LineComment } from './gen/review.v1';

export function displayAnchor(item: LineComment, version: number): Anchor | undefined {
  if (item.display?.diff_version === version) return item.display.anchor;
  return item.diff_version === version ? item.anchor : undefined;
}

export function lineCommentHeading(item: LineComment): string {
  const start = item.anchor?.start_line;
  const end = item.anchor?.end_line;
  return start === end ? `Comment on line ${start}` : `Comment on lines ${start}–${end}`;
}
