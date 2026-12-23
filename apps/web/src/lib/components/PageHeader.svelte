<script lang="ts">
  export let eyebrow = '';
  export let title: string;
  export let description = '';
</script>

<div class="page-header">
  <div>
    {#if eyebrow}<p class="eyebrow">{eyebrow}</p>{/if}
    <h1>{title}</h1>
    {#if description}<p>{description}</p>{/if}
  </div>
  <div class="page-actions"><slot /></div>
</div>
