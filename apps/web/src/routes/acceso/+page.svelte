<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { authStatus, login, setupOwner } from '#lib/api.ts';
  import { signIn } from '#lib/session.ts';
  import { errorMessage } from '#lib/format.ts';
  import { DEFAULT_ADMIN_PIN, DEFAULT_ADMIN_USERNAME } from '#lib/types.ts';
  import type { AuthResponse } from '#lib/types.ts';

  type Mode = 'login' | 'owner-setup';

  let mode = $state<Mode>('owner-setup');
  let ownerSetupAvailable = $state(true);
  let adminUsername = $state(DEFAULT_ADMIN_USERNAME);
  let adminPassword = $state(DEFAULT_ADMIN_PIN);
  let ownerUsername = $state('jefe');
  let ownerPin = $state('');
  let ownerPinConfirmation = $state('');
  let loginUsername = $state('');
  let loginPassword = $state('');
  let loading = $state(false);
  let checkingStatus = $state(true);
  let statusAvailable = $state(false);
  let error = $state('');

  async function checkStatus(): Promise<void> {
    checkingStatus = true;
    error = '';
    try {
      const status = await authStatus();
      ownerSetupAvailable = status.needs_owner_setup === true || status.needs_setup;
      mode = ownerSetupAvailable ? 'owner-setup' : 'login';
      statusAvailable = true;
    } catch (cause) {
      statusAvailable = false;
      error = errorMessage(cause);
    } finally {
      checkingStatus = false;
    }
  }

  onMount(() => { void checkStatus(); });

  function changeMode(next: Mode): void {
    mode = next;
    error = '';
  }

  async function finish(session: AuthResponse): Promise<void> {
    await signIn(session);
    await goto('/');
  }

  async function submitOwner(): Promise<void> {
    if (!statusAvailable) {
      await checkStatus();
      return;
    }
    error = '';
    if (!adminUsername.trim() || !adminPassword) {
      error = 'Indica el usuario y el PIN actual de Admin.';
      return;
    }
    if (!ownerUsername.trim()) {
      error = 'Indica el nombre de usuario del Jefe.';
      return;
    }
    if (!/^\d{6}$/.test(ownerPin)) {
      error = 'El PIN del Jefe debe tener 6 dígitos numéricos.';
      return;
    }
    if (ownerPin !== ownerPinConfirmation) {
      error = 'La confirmación del PIN no coincide.';
      return;
    }
    loading = true;
    try {
      const session = await setupOwner({
        admin_username: adminUsername.trim(),
        admin_password: adminPassword,
        username: ownerUsername.trim(),
        password: ownerPin,
        password_confirmation: ownerPinConfirmation
      });
      await finish(session);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  async function submitLogin(): Promise<void> {
    if (!statusAvailable) {
      await checkStatus();
      return;
    }
    error = '';
    if (!loginUsername.trim() || !loginPassword) {
      error = 'Indica tu usuario y PIN.';
      return;
    }
    loading = true;
    try {
      const session = await login(loginUsername.trim(), loginPassword);
      await finish(session);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }
</script>

<svelte:head><title>{mode === 'owner-setup' ? 'Configurar el negocio' : 'Acceder'} · VXP</title></svelte:head>

<main class="auth-page">
  <section class="auth-form-side">
    <div class="auth-form">
      <a class="auth-brand" href="/acceso">VXP</a>
      {#if mode === 'owner-setup'}
        <h1>Configurar el negocio</h1>
        <p class="small auth-note">Admin es la cuenta técnica del desarrollador. El dueño del negocio creará aquí su cuenta Jefe y su propio PIN; los demás usuarios podrán crearse después.</p>

        {#if error}<p class="form-error" role="alert">{error}</p>{/if}
        <form onsubmit={preventDefault(submitOwner)}>
          <div class="auth-section">
            <h2>Acceso técnico</h2>
            <p class="field-hint">En una instalación nueva, Admin usa el usuario <strong>admin</strong> y el PIN <strong>910409</strong>. Si el desarrollador ya cambió el PIN, utiliza el actual.</p>
            <div class="field">
              <label for="admin-username">Usuario Admin</label>
              <input id="admin-username" name="admin-username" bind:value={adminUsername} autocomplete="username" required={statusAvailable} maxlength="64" />
            </div>
            <div class="field">
              <label for="admin-password">PIN o contraseña Admin actual</label>
              <input id="admin-password" name="admin-password" type="password" bind:value={adminPassword} autocomplete="current-password" required={statusAvailable} maxlength="128" />
            </div>
          </div>

          <div class="auth-section">
            <h2>Dueño del negocio</h2>
            <div class="field">
              <label for="owner-username">Usuario Jefe</label>
              <input id="owner-username" name="owner-username" bind:value={ownerUsername} autocomplete="username" required={statusAvailable} maxlength="64" />
            </div>
            <div class="field">
              <label for="owner-pin">Tu PIN de Jefe</label>
              <input id="owner-pin" name="owner-pin" type="password" inputmode="numeric" pattern="[0-9]*" minlength="6" maxlength="6" bind:value={ownerPin} autocomplete="new-password" required={statusAvailable} />
              <span class="field-hint">Elige 6 dígitos numéricos.</span>
            </div>
            <div class="field">
              <label for="owner-pin-confirmation">Confirmar PIN</label>
              <input id="owner-pin-confirmation" name="owner-pin-confirmation" type="password" inputmode="numeric" pattern="[0-9]*" minlength="6" maxlength="6" bind:value={ownerPinConfirmation} autocomplete="new-password" required={statusAvailable} />
            </div>
          </div>

          <button class="button button-primary button-full" type="submit" disabled={loading || checkingStatus || !statusAvailable} aria-busy={loading || checkingStatus}>
            {#if loading || checkingStatus}<span class="spinner"></span>{/if}
            {checkingStatus ? 'Comprobando…' : !statusAvailable ? 'Reintentar' : loading ? 'Creando…' : 'Crear Jefe y entrar'}
          </button>
        </form>
        <div class="auth-actions">
          <button class="button button-ghost button-full" type="button" onclick={() => changeMode('login')}>Ya tengo una cuenta</button>
        </div>
      {:else}
        <h1>Acceder</h1>
        <p class="small auth-note">Admin corresponde al desarrollador; Jefe corresponde al dueño del negocio. Podrás crear los demás usuarios después desde Usuarios.</p>

        {#if error}<p class="form-error" role="alert">{error}</p>{/if}
        <form onsubmit={preventDefault(submitLogin)}>
          <div class="field">
            <label for="login-username">Usuario</label>
            <input id="login-username" name="username" bind:value={loginUsername} autocomplete="username" required={statusAvailable} maxlength="64" />
          </div>
          <div class="field">
            <label for="login-password">PIN o contraseña</label>
            <input id="login-password" name="password" type="password" bind:value={loginPassword} autocomplete="current-password" required={statusAvailable} maxlength="128" />
            <span class="field-hint">PIN de 4 o 6 dígitos; también se admiten contraseñas legacy.</span>
          </div>
          <button class="button button-primary button-full" type="submit" disabled={loading || checkingStatus || !statusAvailable} aria-busy={loading || checkingStatus}>
            {#if loading || checkingStatus}<span class="spinner"></span>{/if}
            {checkingStatus ? 'Comprobando…' : !statusAvailable ? 'Reintentar' : loading ? 'Entrando…' : 'Entrar'}
          </button>
        </form>
        <div class="auth-actions">
          {#if ownerSetupAvailable}<button class="button button-ghost button-full" type="button" onclick={() => changeMode('owner-setup')}>Configurar el Jefe por primera vez</button>{/if}
        </div>
      {/if}
    </div>
  </section>
</main>

<style>
  .auth-note { max-width: 42rem; line-height: 1.5; }
  .auth-section { display: grid; gap: .75rem; margin: 0 0 1rem; padding: .9rem; border: 1px solid var(--border); border-radius: .65rem; }
  .auth-section h2 { margin: 0; font-size: 1rem; }
  .auth-section .field-hint { margin: 0; }
  .auth-actions { display: grid; gap: .5rem; margin-top: .75rem; }
</style>
