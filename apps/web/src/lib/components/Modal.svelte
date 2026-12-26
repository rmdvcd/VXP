<script lang="ts">
  import { onMount, tick } from 'svelte';

  interface Props {
    labelledBy: string;
    describedBy?: string | undefined;
    compact?: boolean;
    onClose: () => void;
    children?: import('svelte').Snippet;
  }

  let {
    labelledBy,
    describedBy = undefined,
    compact = false,
    onClose,
    children
  }: Props = $props();

  const focusableSelector = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  let dialog = $state<HTMLDivElement>();
  let previouslyFocused: HTMLElement | null = null;

  function focusableElements(): HTMLElement[] {
    if (!dialog) return [];
    return Array.from(dialog.querySelectorAll<HTMLElement>(focusableSelector));
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (!dialog) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key !== 'Tab') return;

    const elements = focusableElements();
    if (!elements.length) {
      event.preventDefault();
      dialog.focus();
      return;
    }
    const first = elements[0];
    const last = elements[elements.length - 1];
    if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    } else if (!dialog.contains(document.activeElement)) {
      event.preventDefault();
      first.focus();
    }
  }

  function closeOnBackdrop(event: MouseEvent): void {
    if (event.target === event.currentTarget) onClose();
  }

  onMount(() => {
    previouslyFocused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    document.addEventListener('keydown', handleKeydown);
    void tick().then(() => {
      if (!dialog?.isConnected) return;
      (focusableElements()[0] || dialog).focus();
    });
    return () => {
      document.removeEventListener('keydown', handleKeydown);
      if (previouslyFocused?.isConnected) previouslyFocused.focus();
    };
  });
</script>

<div class="vxp-modal-backdrop" role="presentation" onclick={closeOnBackdrop}>
  <div
    bind:this={dialog}
    class="vxp-modal{compact ? ' compact' : ''}"
    role="dialog"
    aria-modal="true"
    aria-labelledby={labelledBy}
    aria-describedby={describedBy}
    tabindex="-1"
  >
    {@render children?.()}
  </div>
</div>
