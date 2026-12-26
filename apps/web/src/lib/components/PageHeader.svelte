<script lang="ts">
  interface Props {
    title: string;
    children?: import('svelte').Snippet;
  }

  let { title, children }: Props = $props();
</script>

<div class="page-header">
  <div><h1>{title}</h1></div>
  <div class="page-actions">{@render children?.()}</div>
</div>
