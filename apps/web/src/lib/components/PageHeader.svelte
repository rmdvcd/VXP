<script lang="ts">
  export let title: string;
</script>

<div class="page-header">
  <div><h1>{title}</h1></div>
  <div class="page-actions"><slot /></div>
</div>
