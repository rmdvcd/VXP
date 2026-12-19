<script lang="ts">
  import { onMount } from 'svelte';
  import { createPairing, createUser as createUserRequest, listDevices, listUsers, revokeDevice } from '$lib/api';
  import { errorMessage, formatDate } from '$lib/format';
  import { setTheme, theme } from '$lib/theme';
  import { user } from '$lib/session';
  import type { Device, PairingChallenge, Role, User } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';
  import QrCode from '$lib/components/QrCode.svelte';

  let devices: Device[] = [];
  let users: User[] = [];
  let challenge: PairingChallenge | null = null;
  let loading = true;
  let error = '';
  let success = '';
  let health = 'Comprobando…';
  let newUsername = '';
  let newPassword = '';
  let newRole: Role = 'manager';

  $: isAdmin = $user?.role === 'admin';

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const healthResponse = await fetch('/healthz');
      health = healthResponse.ok ? 'Servidor y base de datos operativos' : 'El servidor no respondió correctamente';
      if (isAdmin) [devices, users] = await Promise.all([listDevices(), listUsers()]);
    } catch (cause) {
      error = errorMessage(cause);
      health = 'Sin conexión';
    } finally {
      loading = false;
    }
  }

  async function makePairing(): Promise<void> {
    error = '';
    success = '';
    try {
      challenge = await createPairing(window.location.origin);
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  async function addUser(): Promise<void> {
    error = '';
    success = '';
    try {
      await createUserRequest(newUsername, newPassword, newRole);
      success = `Usuario ${newUsername} creado.`;
      newUsername = '';
      newPassword = '';
      newRole = 'manager';
      users = await listUsers();
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  async function revoke(id: string, name: string): Promise<void> {
    if (!window.confirm(`¿Revocar el acceso de ${name}?`)) return;
    try {
      await revokeDevice(id);
      devices = await listDevices();
      success = 'Dispositivo revocado.';
    } catch (cause) {
      error = errorMessage(cause);
    }
  }
</script>

<svelte:head><title>Ajustes · VXP</title></svelte:head>

<div class="page-header"><div><p class="eyebrow">Configuración</p><h1>Ajustes y dispositivos</h1><p>Gestiona la apariencia, el acceso y la conexión de tus dispositivos en LAN.</p></div></div>
{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if success}<p class="form-success" role="status">{success}</p>{/if}

<div class="vxp-stack">
  <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Apariencia</p><h2>Tema de la interfaz</h2></div></div><div class="row"><button class="button { $theme === 'light' ? 'button-primary' : 'button-secondary' }" type="button" on:click={() => setTheme('light')}><Icon name="sun" size={18} />Clara</button><button class="button { $theme === 'dark' ? 'button-primary' : 'button-secondary' }" type="button" on:click={() => setTheme('dark')}><Icon name="moon" size={18} />Oscura</button><span class="badge badge-success" style="margin-left:auto">{health}</span></div></section>

  {#if isAdmin}
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">LAN · Android / iOS / navegador</p><h2>Emparejar un dispositivo</h2></div><button class="button button-primary" type="button" on:click={makePairing}><Icon name="qr" size={18} />Generar QR</button></div>
      {#if challenge}
        <div class="pairing-grid"><QrCode value={challenge.url} /><div><h3>Escanea con la app móvil</h3><p class="small">El código caduca en 5 minutos. El dispositivo quedará con permisos de solo lectura; después podrás iniciar sesión con un usuario autorizado.</p><label class="field-label" for="pairing-url">Enlace de emparejamiento</label><div id="pairing-url" class="code-box">{challenge.url}</div><p class="field-hint">Para que el QR sea accesible desde otra red, abre VXP mediante la dirección LAN del desktop y confirma VXP_ALLOW_LAN=true.</p></div></div>
      {:else}<div class="empty-state" style="padding:1rem 0"><span class="state-icon"><Icon name="qr" /></span><h3>Conecta tu siguiente dispositivo</h3><p>Genera un código temporal sin compartir contraseñas ni datos de negocio.</p><button class="button button-secondary" type="button" on:click={makePairing}>Crear código de emparejamiento</button></div>{/if}
    </section>

    <div class="dashboard-grid">
      <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Accesos</p><h2>Usuarios</h2></div><span class="badge badge-primary">{users.length}</span></div>{#if loading}<span class="skeleton" style="height:120px"></span>{:else}<div class="table-wrap"><table><tbody>{#each users as account (account.id)}<tr><td data-label="Usuario"><strong>{account.username}</strong><small>{account.id}</small></td><td data-label="Rol"><span class="badge badge-primary">{account.role}</span></td></tr>{/each}</tbody></table></div>{/if}
        <hr class="divider" /><h3>Añadir usuario</h3><form on:submit|preventDefault={addUser}><div class="form-grid"><div class="field"><label for="new-username">Usuario</label><input id="new-username" bind:value={newUsername} required /></div><div class="field"><label for="new-role">Rol</label><select id="new-role" bind:value={newRole}><option value="manager">Gestor</option><option value="operator">Operador</option><option value="reader">Lectura</option><option value="admin">Administrador</option></select></div><div class="field field-full"><label for="new-password">Contraseña temporal</label><input id="new-password" type="password" minlength="12" bind:value={newPassword} required autocomplete="new-password" /></div></div><button class="button button-secondary" type="submit" style="margin-top:1rem">Crear usuario</button></form>
      </section>

      <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Seguridad</p><h2>Dispositivos emparejados</h2></div><span class="badge badge-primary">{devices.length}</span></div>{#if devices.length}<div class="vxp-stack" style="gap:.75rem">{#each devices as device (device.id)}<div class="row-between"><div><strong>{device.name}</strong><p class="small" style="margin:.2rem 0 0">{device.role} · {formatDate(device.created_at)}</p></div><button class="button button-danger button-small" type="button" on:click={() => revoke(device.id, device.name)}>Revocar</button></div>{/each}</div>{:else}<div class="empty-state" style="padding:1rem 0"><span class="state-icon"><Icon name="settings" /></span><h3>Sin dispositivos</h3><p class="small">Los dispositivos emparejados aparecerán aquí.</p></div>{/if}</section>
    </div>
  {:else}
    <section class="vxp-card"><div class="empty-state"><span class="state-icon"><Icon name="settings" /></span><h3>Solo lectura</h3><p>Tu rol no permite administran usuarios o dispositivos. Contacta con un administrador si necesitas cambiar los permisos.</p></div></section>
  {/if}
</div>
