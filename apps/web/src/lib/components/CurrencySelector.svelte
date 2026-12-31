<script lang="ts">
  import {
    DISPLAY_CURRENCIES,
    currencyPreference,
    saveExchangeRates,
    selectDisplayCurrency,
    type DisplayCurrency
  } from '#lib/currency.ts';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  let showRates = $state(false);
  let pendingCurrency = $state<DisplayCurrency>('USD');
  let usd = $state(0);
  let eur = $state(0);
  let error = $state('');

  function change(event: Event): void {
    const selected = (event.currentTarget as HTMLSelectElement).value as DisplayCurrency;
    if (!DISPLAY_CURRENCIES.includes(selected)) return;
    if (selected === 'CUP') {
      selectDisplayCurrency('CUP');
      return;
    }
    // USD y EUR siempre piden una tasa manual antes de convertir importes.
    pendingCurrency = selected;
    usd = $currencyPreference.rates.USD || 0;
    eur = $currencyPreference.rates.EUR || 0;
    error = '';
    showRates = true;
  }

  function closeRates(): void {
    showRates = false;
    error = '';
  }

  function saveRates(event: SubmitEvent): void {
    event.preventDefault();
    if (!saveExchangeRates(usd, eur)) {
      error = 'Introduce tasas positivas y válidas: CUP por 1 USD y CUP por 1 EUR.';
      return;
    }
    selectDisplayCurrency(pendingCurrency);
    showRates = false;
  }
</script>

<label class="currency-control">
  <span class="sr-only">Moneda de visualización</span>
  <Icon name="moneda" size={16} />
  <select
    class="currency-select"
    aria-label="Moneda de visualización"
    value={$currencyPreference.selected}
    onchange={change}
  >
    {#each DISPLAY_CURRENCIES as currency}
      <option value={currency}>{currency}</option>
    {/each}
  </select>
</label>

{#if showRates}
  <Modal labelledBy="currency-rates-title" onClose={closeRates} compact>
    <div class="vxp-modal-header">
      <div><h2 id="currency-rates-title">Tasas respecto a CUP</h2><p>Indica cuántos CUP equivalen a una unidad.</p></div>
      <button class="icon-button" type="button" aria-label="Cerrar" onclick={closeRates}><Icon name="close" /></button>
    </div>
    <form onsubmit={saveRates}>
      <div class="form-grid">
        <div class="field">
          <label for="currency-usd-rate">1 USD en CUP</label>
          <input id="currency-usd-rate" type="number" min="0.000001" step="any" bind:value={usd} required />
        </div>
        <div class="field">
          <label for="currency-eur-rate">1 EUR en CUP</label>
          <input id="currency-eur-rate" type="number" min="0.000001" step="any" bind:value={eur} required />
        </div>
      </div>
      {#if error}<p class="form-error" role="alert">{error}</p>{/if}
      <div class="vxp-modal-actions">
        <button class="button button-secondary" type="button" onclick={closeRates}>Cancelar</button>
        <button class="button button-primary" type="submit">Guardar y usar {pendingCurrency}</button>
      </div>
    </form>
  </Modal>
{/if}
