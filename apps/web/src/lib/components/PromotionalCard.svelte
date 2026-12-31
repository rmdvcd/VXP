<script lang="ts">
  import { downloadPromotionalCard } from '#lib/promotionalCard.ts';
  import Icon from './Icon.svelte';

  interface Props {
    name: string;
    price: string;
    category?: string | null;
    sku?: string | null;
  }
  let { name, price, category = null, sku = null }: Props = $props();
  let error = $state('');
  let exporting = $state(false);

  async function exportImage(): Promise<void> {
    exporting = true;
    error = '';
    try { await downloadPromotionalCard({ name, price, category, sku }); }
    catch (cause) { error = cause instanceof Error ? cause.message : 'No se pudo exportar la tarjeta.'; }
    finally { exporting = false; }
  }
</script>

<article class="promotional-card">
  <div class="promotional-card-copy">
    <span>{category || 'Producto o servicio'}</span>
    <strong>{name}</strong>
    <b>{price}</b>
    {#if sku}<small>{sku}</small>{/if}
  </div>
  <button class="icon-button" type="button" disabled={exporting} aria-label={`Exportar ${name} como imagen`} title="Exportar tarjeta como imagen" onclick={exportImage}>
    <Icon name="image" size={18} />
  </button>
  {#if error}<p class="form-error" role="alert">{error}</p>{/if}
</article>

<style>
  .promotional-card { display: flex; align-items: center; justify-content: space-between; gap: .75rem; padding: .8rem; color: var(--text); background: var(--primary-soft); border: 1px solid var(--border); border-radius: .75rem; }
  .promotional-card-copy { display: grid; gap: .2rem; min-width: 0; }
  .promotional-card-copy span, .promotional-card-copy small { color: var(--muted); font-size: .72rem; }
  .promotional-card-copy strong { overflow-wrap: anywhere; }
  .promotional-card-copy b { color: var(--primary); font-size: 1.15rem; }
  .promotional-card .form-error { flex-basis: 100%; }
</style>
