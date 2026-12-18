<script lang="ts">
  import { browser } from '$app/environment';
  import QRCode from 'qrcode';

  export let value: string;
  export let size: number = 220;

  let dataUrl = '';
  let error = '';

  async function render(valueToRender: string): Promise<void> {
    if (!browser || !valueToRender) {
      dataUrl = '';
      return;
    }
    try {
      dataUrl = await QRCode.toDataURL(valueToRender, {
        width: size,
        margin: 2,
        color: { dark: '#102f46', light: '#ffffff' }
      });
      error = '';
    } catch {
      error = 'No se pudo generar el código QR';
    }
  }

  $: if (browser) void render(value);
</script>

<div class="qr-code" aria-live="polite">
  {#if dataUrl}
    <img src={dataUrl} width={size} height={size} alt="Código QR para emparejar un dispositivo con VXP" />
  {:else if error}
    <p class="form-error">{error}</p>
  {:else}
    <div class="qr-placeholder" style={`width:${size}px;height:${size}px`}>Generando QR…</div>
  {/if}
</div>
