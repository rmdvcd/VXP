<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { authStatus, login, setup } from '#lib/api.ts';
  import { signIn } from '#lib/session.ts';
  import { errorMessage } from '#lib/format.ts';

  let mode: 'login' | 'setup' = $state('setup');
  let username = $state('');
  let password = $state('');
  let loading = $state(false);
  let checkingStatus = $state(true);
  let statusAvailable = $state(false);
  let error = $state('');

  async function checkStatus(): Promise<void> {
    checkingStatus = true;
    error = '';
    try {
      const status = await authStatus();
      mode = status.needs_setup ? 'setup' : 'login';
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

<svelte:head><title>{mode === 'setup' ? 'Configurar' : 'Acceder'} · VXP</title></svelte:head>

<main class="auth-page">
  <section class="auth-form-side">
    <div class="auth-form">
      <a class="auth-brand" href="/acceso">VXP</a>
      <h1>{mode === 'setup' ? 'Crear administrador' : 'Acceder'}</h1>
      {#if mode === 'setup'}<p class="small">Crea el primer usuario.</p>{/if}

      {#if error}<p class="form-error" role="alert">{error}</p>{/if}
      <form onsubmit={preventDefault(submit)}>
        <div class="field">
          <label for="username">Usuario</label>
          <input id="username" name="username" bind:value={username} autocomplete="username" required={statusAvailable} />
        </div>
        <div class="field">
          <label for="password">Contraseña</label>
          <input id="password" name="password" type="password" bind:value={password} autocomplete={mode === 'setup' ? 'new-password' : 'current-password'} minlength={statusAvailable && mode === 'setup' ? 12 : undefined} required={statusAvailable} />
          {#if mode === 'setup'}<span class="field-hint">Mínimo 12 caracteres.</span>{/if}
        </div>
        <button class="button button-primary button-full" type="submit" disabled={loading || checkingStatus} aria-busy={loading || checkingStatus}>
          {#if loading || checkingStatus}<span class="spinner"></span>{/if}
          {checkingStatus ? 'Comprobando…' : !statusAvailable ? 'Reintentar' : mode === 'setup' ? 'Crear administrador' : 'Entrar'}
        </button>
      </form>
    </div>
  </section>
</main>
