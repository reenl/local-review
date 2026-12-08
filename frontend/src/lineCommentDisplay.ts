import type { Anchor, LineComment } from './gen/review.v1';

export function displayAnchor(item: LineComment, version: number): Anchor | undefined {
  if (item.display?.diff_version === version) return item.display.anchor;
  return item.diff_version === version ? item.anchor : undefined;
}
