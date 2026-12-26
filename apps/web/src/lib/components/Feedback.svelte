<script lang="ts">
  interface Props {
    error?: string;
    success?: string;
  }

  let { error = '', success = '' }: Props = $props();
</script>

{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if success}<p class="form-success" role="status">{success}</p>{/if}
