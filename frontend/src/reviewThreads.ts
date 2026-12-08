import type { ComputedRef, InjectionKey } from 'vue';

export interface ReviewThreadControls {
  collapsed: Set<number>;
  drafts: Map<number, string>;
  errors: Map<number, string>;
  disabled: ComputedRef<boolean>;
  readOnly: ComputedRef<boolean>;
  reply: (id: number) => Promise<void>;
  resolve: (id: number, resolved: boolean) => Promise<void>;
}

export const reviewThreadControls: InjectionKey<ReviewThreadControls> = Symbol('Review threads');
