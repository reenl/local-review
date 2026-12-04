import { DiffVersion } from '../gen/review.v1';

export type VersionSelector = 'latest' | number;

const DIFF_VERSION_ROUTE = '/api/diff-version';

export async function fetchDiffVersion(selector: VersionSelector): Promise<DiffVersion> {
  const response = await fetch(`${DIFF_VERSION_ROUTE}/${selector}`);
  if (!response.ok) {
    throw new Error(`the Review session answered ${response.status} for ${selector}`);
  }
  return DiffVersion.decode(new Uint8Array(await response.arrayBuffer()));
}
