<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createBranch, createUser, listBranches, listUsersPage, updateUser, updateUserBranches } from '#lib/api.ts';
  import { CAPABILITY_LABELS, canAssignRole, canEditUser, canManageAdmins, canManageUsers, capabilitiesForRole, capabilitiesForSubject, isDeveloperOnlyCapability, pinLengthForRole, roleLabel, validPinForRole } from '#lib/authz.ts';
  import { errorMessage } from '#lib/format.ts';
  import { user } from '#lib/session.ts';
  import { CANONICAL_ROLES } from '#lib/types.ts';
  import type { Branch, Capability, Role, User, UserInput, UserUpdateInput } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Modal from '#lib/components/Modal.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';
  import PageState from '#lib/components/PageState.svelte';
  import CapabilityPicker from '#lib/components/CapabilityPicker.svelte';

  let users: User[] = $state([]);
  let branches: Branch[] = $state([]);
  let assignmentUser: User | null = $state(null);
  let assignmentBranchIds: string[] = $state([]);
  let newBranchName = $state('');
  let showBranchForm = $state(false);
  let totalUsers: number | null = $state(null);
  let loading = $state(true);
  let loadingMore = $state(false);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');
  let dialogError = $state('');
  let form: UserInput = $state({ username: '', password: '', role: 'vendedor' });
  let editing: User | null = $state(null);
  let editRole: Role = $state('vendedor');
  let editCapabilities: Capability[] = $state(capabilitiesForRole('vendedor'));
  let inheritRolePermissions = $state(false);
  let editPassword = $state('');
  let activeUser: User | null = $state(null);
  let allowed = $derived(canManageUsers($user));
  let developerAdmin = $derived(canManageAdmins($user));
  let assignableRoles = $derived(CANONICAL_ROLES.filter((role) => canAssignRole($user, role)));
  let hasMore = $derived(totalUsers === null ? users.length >= 50 : users.length < totalUsers);
  function hasAdministration(item: User): boolean {
    return canManageAdmins(item);
  }
  let activeAdminCount = $derived(users.filter((item) => item.active && hasAdministration(item)).length);

  onMount(() => { if (allowed) void load(); else loading = false; });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const [page, branchResponse] = await Promise.all([
        listUsersPage({ limit: 50, offset: 0 }), listBranches()
      ]);
      users = page.items;
      branches = branchResponse.branches;
      totalUsers = page.total;
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  async function loadMore(): Promise<void> {
    if (loadingMore || !hasMore) return;
    loadingMore = true;
    error = '';
    try {
      const page = await listUsersPage({ limit: 50, offset: users.length });
      users = [...users, ...page.items.filter((item) => !users.some((current) => current.id === item.id))];
      totalUsers = page.total;
    } catch (cause) { error = errorMessage(cause); }
    finally { loadingMore = false; }
  }

  async function submit(): Promise<void> {
    if (!allowed) return;
    error = '';
    if (!canAssignRole($user, form.role)) {
      error = 'Jefe no puede crear cuentas Admin; esa gestión corresponde al desarrollador.';
      return;
    }
    if (!validPinForRole(form.role, form.password)) {
      error = `El PIN de ${roleLabel(form.role)} debe tener ${pinLengthForRole(form.role)} dígitos numéricos.`;
      return;
    }
    saving = true;
    success = '';
    try {
      await createUser(form);
      success = 'Usuario creado.';
      form = { username: '', password: '', role: 'vendedor' };
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  function openEdit(item: User): void {
    if (!canEditUser($user, item)) return;
    editing = item;
    editRole = item.role;
    editCapabilities = capabilitiesForSubject(item).filter((capability) =>
      developerAdmin || !isDeveloperOnlyCapability(capability));
    inheritRolePermissions = item.permissions_overridden !== true;
    editPassword = '';
    dialogError = '';
    success = '';
  }

  function closeEdit(): void {
    if (saving) return;
    editing = null;
    inheritRolePermissions = false;
    editPassword = '';
    dialogError = '';
  }

  async function submitEdit(): Promise<void> {
    const current = editing;
    if (!current || !canEditUser($user, current)) return;
    if (!canAssignRole($user, editRole)) {
      dialogError = 'Jefe no puede asignar el rol Admin.';
      return;
    }
    if (editPassword && !validPinForRole(editRole, editPassword)) {
      dialogError = `El PIN de ${roleLabel(editRole)} debe tener ${pinLengthForRole(editRole)} dígitos numéricos.`;
      return;
    }
    const input: UserUpdateInput = { role: editRole };
    if (inheritRolePermissions) input.reset_permissions = true;
    else input.capabilities = editCapabilities;
    if (editPassword) input.password = editPassword;
    saving = true;
    dialogError = '';
    success = '';
    try {
      const updated = await updateUser(current.id, input);
      editing = null;
      inheritRolePermissions = false;
      editPassword = '';
      success = `Usuario ${updated.username} actualizado.`;
      await load();
    } catch (cause) { dialogError = errorMessage(cause); }
    finally { saving = false; }
  }

  function requestActive(item: User): void {
    if (!canEditUser($user, item)) return;
    if (item.active && item.id === $user?.id) {
      dialogError = 'No puedes desactivar tu propia cuenta.';
      return;
    }
    activeUser = item;
    dialogError = '';
    success = '';
  }

  function closeActive(): void {
    if (saving) return;
    activeUser = null;
    dialogError = '';
  }

  async function confirmActive(): Promise<void> {
    const current = activeUser;
    if (!current || !canEditUser($user, current)) return;
    if (current.active && current.id === $user?.id) {
      dialogError = 'No puedes desactivar tu propia cuenta.';
      return;
    }
    saving = true;
    dialogError = '';
    success = '';
    try {
      const updated = await updateUser(current.id, { active: !current.active });
      activeUser = null;
      success = updated.active ? 'Usuario reactivado.' : 'Usuario desactivado; sus sesiones se cerraron.';
      await load();
    } catch (cause) { dialogError = errorMessage(cause); }
    finally { saving = false; }
  }

  function branchLabel(id: string): string {
    return branches.find((branch) => branch.id === id)?.name || id;
  }

  function openAssignment(item: User): void {
    if (!canEditUser($user, item)) return;
    assignmentUser = item;
    assignmentBranchIds = [...(item.branch_ids || [])];
    dialogError = '';
  }

  function closeAssignment(): void {
    if (saving) return;
    assignmentUser = null;
    assignmentBranchIds = [];
    dialogError = '';
  }

  async function saveAssignment(): Promise<void> {
    const current = assignmentUser;
    if (!current || !canEditUser($user, current)) return;
    if (assignmentBranchIds.length === 0) {
      dialogError = 'Selecciona al menos una sucursal.';
      return;
    }
    saving = true;
    dialogError = '';
    try {
      await updateUserBranches(current.id, assignmentBranchIds);
      assignmentUser = null;
      success = `Sucursales de ${current.username} actualizadas.`;
      await load();
    } catch (cause) { dialogError = errorMessage(cause); }
    finally { saving = false; }
  }

  async function submitBranch(): Promise<void> {
    if (!allowed || !newBranchName.trim()) return;
    saving = true;
    dialogError = '';
    try {
      await createBranch(newBranchName.trim());
      newBranchName = '';
      showBranchForm = false;
      success = 'Sucursal creada. Asigna las que correspondan a cada usuario.';
      await load();
    } catch (cause) { dialogError = errorMessage(cause); }
    finally { saving = false; }
  }

  function isLastActiveAdmin(item: User): boolean {
    return item.active && hasAdministration(item) && activeAdminCount === 1 && totalUsers !== null && users.length >= totalUsers;
  }
</script>

<svelte:head><title>Usuarios · VXP</title></svelte:head>

<PageHeader title="Usuarios">
  {#if allowed}<button class="button button-secondary" type="button" data-detail="advanced" onclick={() => { showBranchForm = !showBranchForm; dialogError = ''; }}>Sucursales</button>{/if}
</PageHeader>
{#if !allowed}<p class="form-error" role="alert">Solo Admin (desarrollador) o Jefe puede gestionar usuarios.</p>{:else}
  <Feedback {error} {success} />
  {#if showBranchForm}
    <section class="vxp-card" data-detail="advanced"><form class="row" onsubmit={preventDefault(submitBranch)}>
      <div class="field"><label for="new-branch">Nueva sucursal</label><input id="new-branch" bind:value={newBranchName} required maxlength="120" /></div>
      <button class="button button-primary" type="submit" disabled={saving || !newBranchName.trim()}>Crear sucursal</button>
    </form>{#if dialogError}<p class="form-error" role="alert">{dialogError}</p>{/if}</section>
  {/if}
  <div class="dashboard-grid">
    <section class="vxp-card">
      <div class="section-header"><h2>Usuarios</h2><span class="badge badge-primary">{totalUsers === null ? users.length : `${users.length} de ${totalUsers}`}</span></div>
      <PageState {loading} {error} empty={users.length === 0} title="Sin usuarios" onRetry={load}>
        <div class="table-wrap"><table><thead><tr><th>Usuario</th><th>Rol</th><th>Sucursales</th><th>Estado</th><th data-detail="advanced"><span class="sr-only">Acciones</span></th></tr></thead><tbody>
          {#each users as item (item.id)}<tr>
            <td data-label="Usuario"><strong>{item.username}</strong>{#if item.id === $user?.id}<small>Tu cuenta</small>{/if}</td>
            <td data-label="Rol">{roleLabel(item.role)}<small title={capabilitiesForSubject(item).map((capability) => CAPABILITY_LABELS[capability]).join(', ')}>{capabilitiesForSubject(item).length} capacidades</small></td>
            <td data-label="Sucursales" data-detail="advanced"><button class="button button-ghost button-small" type="button" disabled={!canEditUser($user, item)} title={canEditUser($user, item) ? 'Asignar sucursales' : 'Sólo Admin puede gestionar esta cuenta'} onclick={() => openAssignment(item)}>{(item.branch_ids || []).map(branchLabel).join(', ') || 'Sin asignar'}</button></td>
            <td data-label="Estado"><span class="badge {item.active ? 'badge-success' : 'badge-warning'}">{item.active ? 'Activo' : 'Inactivo'}</span></td>
            <td data-label="Acciones" data-detail="advanced"><div class="row" style="justify-content:flex-end">
              <button class="icon-button" type="button" aria-label={`Editar ${item.username}`} title={canEditUser($user, item) ? 'Editar rol o contraseña' : 'Sólo Admin puede editar esta cuenta'} disabled={!canEditUser($user, item)} onclick={() => openEdit(item)}><Icon name="edit" size={17} /></button>
              <button class="button button-ghost button-small" type="button" disabled={!canEditUser($user, item) || (item.active && item.id === $user?.id) || isLastActiveAdmin(item)} title={!canEditUser($user, item) ? 'Sólo Admin puede gestionar esta cuenta' : item.active && item.id === $user?.id ? 'No puedes desactivar tu propia cuenta' : item.active ? 'Desactivar usuario' : 'Reactivar usuario'} onclick={() => requestActive(item)}>{item.active ? 'Desactivar' : 'Reactivar'}</button>
            </div></td>
          </tr>{/each}
        </tbody></table></div>
      </PageState>
      {#if hasMore && !loading}<button class="button button-secondary button-full" type="button" disabled={loadingMore} onclick={loadMore}>{loadingMore ? 'Cargando…' : 'Cargar más usuarios'}</button>{/if}
    </section>
    <section class="vxp-card" data-detail="advanced"><div class="section-header"><h2>Nuevo usuario</h2></div>
      {#if !developerAdmin}<p class="field-hint">Jefe puede crear empleados; las cuentas Admin las gestiona el desarrollador.</p>{/if}
      <form onsubmit={preventDefault(submit)} class="vxp-stack">
        <div class="field"><label for="new-username">Usuario</label><input id="new-username" bind:value={form.username} required autocomplete="off" maxlength="64" /></div>
        <div class="field"><label for="new-password">PIN</label><input id="new-password" type="password" inputmode="numeric" pattern="[0-9]*" bind:value={form.password} required minlength={pinLengthForRole(form.role)} maxlength={pinLengthForRole(form.role)} autocomplete="new-password" /><span class="field-hint">{pinLengthForRole(form.role)} dígitos numéricos para {roleLabel(form.role)}.</span></div>
        <div class="field"><label for="new-role">Rol</label><select id="new-role" bind:value={form.role} onchange={() => { form.capabilities = undefined; }}>{#each assignableRoles as role}<option value={role}>{roleLabel(role)}{role === 'admin' ? ' (desarrollador)' : ''}</option>{/each}</select></div>
        <CapabilityPicker value={form.capabilities ?? capabilitiesForRole(form.role)} developerOnly={!developerAdmin} onChange={(capabilities) => { form.capabilities = capabilities; }} />
        <button class="button button-secondary button-small" type="button" onclick={() => { form.capabilities = undefined; }}>Usar permisos del rol</button>
        {#if form.capabilities === undefined}<p class="field-hint">Sin override: heredará las capacidades del rol seleccionado.</p>{/if}
        <button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Creando…' : 'Crear usuario'}</button>
      </form>
    </section>
  </div>
{/if}

{#if editing}
  <Modal labelledBy="edit-user-title" describedBy="edit-user-description" onClose={closeEdit}>
    <div class="vxp-modal-header"><div><h2 id="edit-user-title">Editar {editing.username}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={saving} onclick={closeEdit}><Icon name="close" /></button></div>
    <p id="edit-user-description" class="small">Actualiza el rol, sus capacidades o el PIN. Si dejas el PIN vacío se conservará el actual.</p>
    {#if dialogError}<p class="form-error" role="alert">{dialogError}</p>{/if}
    <form onsubmit={preventDefault(submitEdit)} class="vxp-stack">
        <div class="field"><label for="edit-role">Rol</label><select id="edit-role" bind:value={editRole} onchange={() => { editCapabilities = capabilitiesForRole(editRole); inheritRolePermissions = true; }}>{#if !CANONICAL_ROLES.some((role) => role === editRole)}<option value={editRole}>{roleLabel(editRole)} (legacy, conservar)</option>{/if}{#each assignableRoles as role}<option value={role}>{roleLabel(role)}{role === 'admin' ? ' (desarrollador)' : ''}</option>{/each}</select></div>
      <CapabilityPicker value={editCapabilities} developerOnly={!developerAdmin} onChange={(capabilities) => { editCapabilities = capabilities; inheritRolePermissions = false; }} />
      <button class="button button-secondary button-small" type="button" onclick={() => { editCapabilities = capabilitiesForRole(editRole); inheritRolePermissions = true; }}>Usar permisos del rol</button>
      {#if inheritRolePermissions}<p class="field-hint">Al guardar se quitará el override y el usuario heredará las capacidades del rol seleccionado.</p>{/if}
      <div class="field"><label for="edit-password">Nuevo PIN <span class="muted">(opcional)</span></label><input id="edit-password" type="password" inputmode="numeric" pattern="[0-9]*" bind:value={editPassword} minlength={pinLengthForRole(editRole)} maxlength={pinLengthForRole(editRole)} autocomplete="new-password" /><span class="field-hint">{pinLengthForRole(editRole)} dígitos numéricos; vacío para no cambiarlo.</span></div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={saving} onclick={closeEdit}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : 'Guardar cambios'}</button></div>
    </form>
  </Modal>
{/if}

{#if assignmentUser}
  <Modal labelledBy="assignment-title" onClose={closeAssignment}>
    <div class="vxp-modal-header"><div><h2 id="assignment-title">Sucursales de {assignmentUser.username}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={saving} onclick={closeAssignment}><Icon name="close" /></button></div>
    <p class="small">El servidor solo permitirá operaciones en las sucursales seleccionadas.</p>
    {#if dialogError}<p class="form-error" role="alert">{dialogError}</p>{/if}
    <div class="vxp-stack">
      {#each branches as branch (branch.id)}
        <label class="row"><input type="checkbox" value={branch.id} bind:group={assignmentBranchIds} />{branch.name}</label>
      {/each}
    </div>
    <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={saving} onclick={closeAssignment}>Cancelar</button><button class="button button-primary" type="button" disabled={saving} onclick={saveAssignment}>{saving ? 'Guardando…' : 'Guardar sucursales'}</button></div>
  </Modal>
{/if}

{#if activeUser}
  <Modal compact labelledBy="active-user-title" describedBy="active-user-description" onClose={closeActive}>
    <div class="vxp-modal-header"><div><h2 id="active-user-title">{activeUser.active ? 'Desactivar' : 'Reactivar'} {activeUser.username}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={saving} onclick={closeActive}><Icon name="close" /></button></div>
    <p id="active-user-description" class="small">{activeUser.active ? 'El usuario no podrá iniciar sesión y se cerrarán sus sesiones. El historial se conservará.' : 'El usuario volverá a poder iniciar sesión.'}</p>
    {#if dialogError}<p class="form-error" role="alert">{dialogError}</p>{/if}
    <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={saving} onclick={closeActive}>Cancelar</button><button class="button {activeUser.active ? 'button-danger' : 'button-primary'}" type="button" disabled={saving} onclick={confirmActive}>{saving ? 'Guardando…' : activeUser.active ? 'Desactivar usuario' : 'Reactivar usuario'}</button></div>
  </Modal>
{/if}
