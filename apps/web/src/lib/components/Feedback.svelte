<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    error?: string;
    success?: string;
  }

  let { error = '', success = '' }: Props = $props();
</script>

{#if error}<p class="form-error" role="alert"><Icon name="error" size={16} /><span>{error}</span></p>{/if}
{#if success}<p class="form-success" role="status"><Icon name="confirmar" size={16} /><span>{success}</span></p>{/if}
