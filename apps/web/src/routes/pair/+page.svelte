<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/stores';
  import { completePairing } from '$lib/api';
  import { errorMessage } from '$lib/format';
  import type { DeviceCredentials } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';

  let token = '';
  let name = '';
  let role: 'reader' | 'operator' = 'reader';
  let credentials: DeviceCredentials | null = null;
  let loading = false;
  let error = '';

  onMount(() => { token = $page.url.searchParams.get('token') || ''; });

  async function submit(): Promise<void> {
    error = '';
    loading = true;
    try {
      credentials = await completePairing(token, name, role);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }
</script>

<svelte:head><title>Emparejar dispositivo · VXP</title></svelte:head>

<main class="auth-form-side" style="min-height:100vh">
  <section class="auth-form">
    <a class="brand" href="/promo" style="padding:0 0 1.5rem"><span class="brand-mark"><img src="/favicon.svg" alt="" /></span><span><strong>VXP</strong><small>Emparejamiento</small></span></a>
    {#if credentials}
      <span class="state-icon text-success"><Icon name="qr" /></span><p class="eyebrow">Dispositivo conectado</p><h1 style="font-size:1.5rem">{credentials.name} está emparejado</h1><p>Guarda esta credencial en tu app móvil. No la compartas por canales públicos.</p><div class="code-box">{credentials.token}</div><p class="field-hint">Rol asignado: {credentials.role}. Para operaciones de venta, inicia sesión con un usuario autorizado.</p><a class="button button-primary button-full" href="/acceso" style="margin-top:1rem">Ir al acceso de usuario</a>
    {:else}
      <span class="state-icon"><Icon name="qr" /></span><p class="eyebrow">Nuevo dispositivo</p><h1 style="font-size:1.5rem">Confirma el emparejamiento</h1><p>Introduce un nombre reconocible para este teléfono o tablet.</p>
      {#if error}<p class="form-error" role="alert">{error}</p>{/if}
      <form on:submit|preventDefault={submit}><div class="field"><label for="device-name">Nombre del dispositivo</label><input id="device-name" bind:value={name} required placeholder="Ej. iPhone de Ana" /></div><div class="field"><label for="device-role">Permisos iniciales</label><select id="device-role" bind:value={role}><option value="reader">Solo lectura</option><option value="operator">Operador</option></select></div>{#if !token}<p class="form-error">Falta el token del enlace QR.</p>{/if}<button class="button button-primary button-full" type="submit" disabled={loading || !token || !name}>{loading ? 'Emparejando…' : 'Confirmar dispositivo'}</button></form>
    {/if}
  </section>
</main>
