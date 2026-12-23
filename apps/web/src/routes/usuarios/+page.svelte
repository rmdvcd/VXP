<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createUser, listUsers } from '$lib/api';
  import { canManageUsers } from '$lib/authz';
  import { errorMessage } from '$lib/format';
  import { user } from '$lib/session';
  import type { Role, User, UserInput } from '$lib/types';
  import Feedback from '$lib/components/Feedback.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import PageState from '$lib/components/PageState.svelte';

  let users: User[] = [];
  let loading = true;
  let saving = false;
  let error = '';
  let success = '';
  let form: UserInput = { username: '', password: '', role: 'operator' };
  $: allowed = canManageUsers($user?.role);

  onMount(() => { if (allowed) void load(); else loading = false; });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try { users = await listUsers(); }
    catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  async function submit(): Promise<void> {
    saving = true;
    error = '';
    success = '';
    try {
      await createUser({ ...form, role: form.role as Role });
      success = 'Usuario creado.';
      form = { username: '', password: '', role: 'operator' };
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }
</script>

<svelte:head><title>Usuarios · VXP</title></svelte:head>

<PageHeader eyebrow="Acceso" title="Usuarios y roles" description="Administra las identidades comerciales. Las contraseñas se almacenan con hash de forma segura en el servidor." />
{#if !allowed}<p class="form-error" role="alert">Solo un administrador puede gestionar usuarios.</p>{:else}
  <Feedback {error} {success} />
  <div class="dashboard-grid">
    <section class="vxp-card"><div class="section-header"><h2>Usuarios</h2><span class="badge badge-primary">{users.length}</span></div>
      <PageState {loading} {error} empty={users.length === 0} title="Sin usuarios" message="Crea el primer usuario comercial." on:retry={load}>
        <div class="table-wrap"><table><thead><tr><th>Usuario</th><th>Rol</th></tr></thead><tbody>{#each users as item (item.id)}<tr><td data-label="Usuario"><strong>{item.username}</strong></td><td data-label="Rol">{item.role}</td></tr>{/each}</tbody></table></div>
      </PageState>
    </section>
    <section class="vxp-card"><div class="section-header"><h2>Nuevo usuario</h2></div>
      <form on:submit|preventDefault={submit} class="vxp-stack">
        <div class="field"><label for="new-username">Usuario</label><input id="new-username" bind:value={form.username} required autocomplete="off" /></div>
        <div class="field"><label for="new-password">Contraseña</label><input id="new-password" type="password" bind:value={form.password} required minlength="12" autocomplete="new-password" /><span class="field-hint">Mínimo 12 caracteres.</span></div>
        <div class="field"><label for="new-role">Rol</label><select id="new-role" bind:value={form.role}><option value="admin">Administrador</option><option value="manager">Gerente</option><option value="operator">Operador</option><option value="reader">Lector</option></select></div>
        <button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Creando…' : 'Crear usuario'}</button>
      </form>
    </section>
  </div>
{/if}
