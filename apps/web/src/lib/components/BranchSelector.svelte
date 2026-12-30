<script lang="ts">
  import { onMount } from 'svelte';
  import { getActiveBranch, listBranches, setActiveBranch, syncPendingOperations } from '#lib/api.ts';
  import { errorMessage } from '#lib/format.ts';
  import { announceBranchChange } from '#lib/branchEvents.ts';
  import { user } from '#lib/session.ts';
  import { canManageUsers, canReadCommercial } from '#lib/authz.ts';
  import type { Branch } from '#lib/types.ts';

  let branches: Branch[] = $state([]);
  let selected = $state(getActiveBranch());
  let loading = $state(true);
  let changing = $state(false);
  let error = $state('');

  let available = $derived(branches.filter((branch) => {
    const assigned = $user?.branch_ids;
    return branch.active && (canManageUsers($user) || (assigned ? assigned.includes(branch.id) : branch.id === 'main'));
  }));

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const response = await listBranches();
      branches = Array.isArray(response.branches) ? response.branches : [];
      const allowed = branches.filter((branch) => {
        const assigned = $user?.branch_ids;
        return branch.active && (canManageUsers($user) || (assigned ? assigned.includes(branch.id) : branch.id === 'main'));
      });
      if (!allowed.some((branch) => branch.id === selected)) {
        const preferred = response.active_branch_id && allowed.some((branch) => branch.id === response.active_branch_id)
          ? response.active_branch_id
          : allowed[0]?.id || '';
        selected = preferred;
        if (preferred) {
          setActiveBranch(preferred);
          announceBranchChange(preferred);
        }
      } else {
        selected = getActiveBranch();
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally { loading = false; }
  }

  async function changeBranch(event: Event): Promise<void> {
    const branch = (event.currentTarget as HTMLSelectElement).value;
    if (!branch || changing) return;
    changing = true;
    error = '';
    try {
      setActiveBranch(branch);
      selected = branch;
      announceBranchChange(branch);
      // Cada sucursal tiene su propia cola; nunca se reenvía a otra sucursal.
      // Un usuario sin permisos comerciales no debe disparar refreshes 403.
      if (canReadCommercial($user)) await syncPendingOperations(true);
    } catch (cause) {
      error = errorMessage(cause);
    } finally { changing = false; }
  }
</script>

<div class="branch-selector">
  <label class="sr-only" for="active-branch">Sucursal activa</label>
  <select id="active-branch" class="input" value={selected} onchange={changeBranch} disabled={loading || changing || available.length === 0} aria-label="Sucursal activa">
    {#if loading}<option value={selected}>Cargando sucursales…</option>{:else}
      {#each available as branch (branch.id)}<option value={branch.id}>{branch.name}</option>{/each}
      {#if available.length === 0}<option value={selected}>Sin sucursal asignada</option>{/if}
    {/if}
  </select>
  {#if error}<span class="sr-only" role="alert">{error}</span>{/if}
</div>
