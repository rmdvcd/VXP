<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { authStatus, login, setup } from '$lib/api';
  import { signIn } from '$lib/session';
  import { errorMessage } from '$lib/format';
  import Icon from '$lib/components/Icon.svelte';

  let mode: 'login' | 'setup' = 'setup';
  let username = '';
  let password = '';
  let loading = false;
  let checkingStatus = true;
  let statusAvailable = false;
  let error = '';
  let needsSetup = true;

  async function checkStatus(): Promise<void> {
    checkingStatus = true;
    error = '';
    try {
      const status = await authStatus();
      needsSetup = status.needs_setup;
      mode = needsSetup ? 'setup' : 'login';
      statusAvailable = true;
    } catch (cause) {
      statusAvailable = false;
      error = errorMessage(cause);
    } finally {
      checkingStatus = false;
    }
  }

  onMount(() => { void checkStatus(); });

  async function submit(): Promise<void> {
    if (!statusAvailable) {
      await checkStatus();
      return;
    }
    error = '';
    loading = true;
    try {
      const session = mode === 'setup' ? await setup(username, password) : await login(username, password);
      await signIn(session);
      await goto('/');
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }
</script>

<svelte:head><title>{mode === 'setup' ? 'Configurar' : 'Entrar'} · VXP</title></svelte:head>

<main class="auth-page">
  <section class="auth-visual" aria-label="Presentación de VXP">
    <a class="brand" href="/promo"><span class="brand-mark"><img src="/favicon.svg" alt="" /></span><span><strong>VXP</strong><small>Ventas e inventario</small></span></a>
    <div>
      <p class="eyebrow" style="color:#a4d5f2">Tu negocio, bajo control</p>
      <h1>Simplicidad para vender. Claridad para crecer.</h1>
      <p>Productos, existencias y ventas en un solo lugar. Sin nube, sin suscripciones y con tus datos cerca de ti.</p>
      <div class="auth-points"><span>100 % local</span><span>PWA instalable</span><span>Funciona offline</span></div>
    </div>
    <p class="small" style="color:#c5e4f4">VXP · Software portable para pequeños negocios</p>
  </section>

  <section class="auth-form-side">
    <div class="auth-form">
      <span class="state-icon"><Icon name={mode === 'setup' ? 'settings' : 'logout'} /></span>
      <p class="eyebrow">{needsSetup ? 'Primer paso' : 'Bienvenido de nuevo'}</p>
      <h2>{mode === 'setup' ? 'Crea tu acceso administrador' : 'Entra en tu espacio VXP'}</h2>
      <p class="small">{mode === 'setup' ? 'Configura el primer usuario. No hay credenciales predeterminadas.' : 'Usa tu usuario y contraseña para continuar.'}</p>

      {#if error}<p class="form-error" role="alert">{error}</p>{/if}
      <form on:submit|preventDefault={submit}>
        <div class="field">
          <label for="username">Usuario</label>
          <input id="username" name="username" bind:value={username} autocomplete="username" required={statusAvailable} placeholder="Ej. admin" />
        </div>
        <div class="field">
          <label for="password">Contraseña</label>
          <input id="password" name="password" type="password" bind:value={password} autocomplete={mode === 'setup' ? 'new-password' : 'current-password'} minlength={statusAvailable && mode === 'setup' ? 12 : undefined} required={statusAvailable} placeholder={mode === 'setup' ? 'Mínimo 12 caracteres' : 'Tu contraseña'} />
          {#if mode === 'setup'}<span class="field-hint">Usa una contraseña única y guárdala en un gestor seguro.</span>{/if}
        </div>
        <button class="button button-primary button-full" type="submit" disabled={loading || checkingStatus} aria-busy={loading || checkingStatus}>
          {#if loading || checkingStatus}<span class="spinner"></span>{/if}
          {checkingStatus ? 'Comprobando…' : !statusAvailable ? 'Reintentar' : mode === 'setup' ? 'Crear administrador' : 'Entrar'}
          {#if !loading && !checkingStatus}<Icon name="arrow" size={17} />{/if}
        </button>
      </form>
      {#if !needsSetup}
        <p class="auth-switch">¿Problemas para entrar? <a href="/promo">Consulta la guía de inicio</a></p>
      {/if}
      <p class="auth-switch muted">¿Solo quieres conocer VXP? <a href="/promo">Ver el sitio promocional</a></p>
    </div>
  </section>
</main>
