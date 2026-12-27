export const BRANCH_CHANGE_EVENT = 'vxp:branch-change';

export function announceBranchChange(branchId: string): void {
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent(BRANCH_CHANGE_EVENT, { detail: branchId }));
  }
}

export function onBranchChange(callback: () => void): () => void {
  if (typeof window === 'undefined') return () => undefined;
  const handler = () => callback();
  window.addEventListener(BRANCH_CHANGE_EVENT, handler);
  return () => window.removeEventListener(BRANCH_CHANGE_EVENT, handler);
}
