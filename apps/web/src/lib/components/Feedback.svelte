<script lang="ts">
  export let error = '';
  export let success = '';
</script>

{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if success}<p class="form-success" role="status">{success}</p>{/if}
