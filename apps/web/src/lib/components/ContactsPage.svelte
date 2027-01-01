<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createContact, deleteContact, listContacts, updateContact, type ContactKind } from '#lib/api.ts';
  import { canManageCustomers } from '#lib/authz.ts';
  import { errorMessage, formatDate } from '#lib/format.ts';
  import { user } from '#lib/session.ts';
  import type { Contact, ContactInput } from '#lib/types.ts';
  import Feedback from './Feedback.svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import PageHeader from './PageHeader.svelte';
  import PageState from './PageState.svelte';
  import TableTools from './TableTools.svelte';
  import { onBranchChange } from '#lib/branchEvents.ts';

  interface Props {
    kind: ContactKind;
  }

  let { kind }: Props = $props();
  let contacts: Contact[] = $state([]);
  let loading = $state(true);
  let error = $state('');
  let success = $state('');
  let includeInactive = $state(false);
  let sortAscending = $state(true);
  let showForm = $state(false);
  let editing: Contact | null = $state(null);
  let saving = $state(false);
  let form: ContactInput = $state(emptyForm());

  let title = 'Clientes';
  let singular = 'cliente';
  let canWrite = $derived(canManageCustomers($user));
  let visibleContacts = $derived([...contacts].sort((a, b) => sortAscending ? a.name.localeCompare(b.name) : b.name.localeCompare(a.name)));

  function toggleSort(): void { sortAscending = !sortAscending; }
  function toggleInactive(): void { includeInactive = !includeInactive; void load(); }

  function emptyForm(): ContactInput {
    return { name: '', email: '', phone: '' };
  }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try { contacts = await listContacts(kind, includeInactive); }
    catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  function openCreate(): void {
    editing = null;
    form = emptyForm();
    showForm = true;
    error = '';
  }

  function openEdit(contact: Contact): void {
    editing = contact;
    form = { name: contact.name, email: contact.email || '', phone: contact.phone || '', expected_revision: contact.revision };
    showForm = true;
    error = '';
  }

  async function submit(): Promise<void> {
    saving = true;
    error = '';
    success = '';
    try {
      const input: ContactInput = {
        name: form.name,
        email: form.email?.trim() || null,
        phone: form.phone?.trim() || null,
        expected_revision: editing?.revision
      };
      if (editing) await updateContact(kind, editing.id, input);
      else await createContact(kind, input);
      showForm = false;
      success = 'Cliente guardado.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function remove(contact: Contact): Promise<void> {
    if (!window.confirm(`¿Archivar a ${contact.name}? Se conservará su historial.`)) return;
    error = '';
    try {
      await deleteContact(kind, contact.id, contact.revision);
      success = 'Contacto archivado.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
  }
</script>

<svelte:head><title>{title} · VXP</title></svelte:head>

<PageHeader {title}>
  {#if canWrite}<button class="button button-primary" type="button" data-detail="advanced" onclick={openCreate}><Icon name="plus" size={18} />Nuevo {singular}</button>{/if}
</PageHeader>

<Feedback {error} {success} />
<div class="section-header">
  <label class="row small"><input type="checkbox" bind:checked={includeInactive} onchange={load} />Incluir archivados</label>
  <div class="row"><span class="badge badge-primary">{visibleContacts.length} registros</span><TableTools title={title} headers={['Nombre', 'Contacto', 'Actualizado']} rows={visibleContacts.map((contact) => [contact.name, contact.email || contact.phone || '', contact.updated_at])} filename={`vxp-${kind}`} onSort={toggleSort} onFilter={toggleInactive} /></div>
</div>

<PageState {loading} {error} empty={contacts.length === 0} title="Sin clientes" onRetry={load}>
  <section class="vxp-card">
    <div class="table-wrap"><table>
      <thead><tr><th>Nombre</th><th>Contacto</th><th>Actualizado</th>{#if canWrite}<th data-detail="advanced"><span class="sr-only">Acciones</span></th>{/if}</tr></thead>
      <tbody>{#each visibleContacts as contact (contact.id)}<tr>
        <td data-label="Nombre"><strong>{contact.name}</strong><small>{contact.active ? 'Activo' : 'Archivado'}</small></td>
        <td data-label="Contacto">{contact.email || '—'}<small>{contact.phone || ''}</small></td>
        <td data-label="Actualizado">{formatDate(contact.updated_at)}</td>
        {#if canWrite}<td data-label="Acciones" data-detail="advanced"><div class="row" style="justify-content:flex-end"><button class="icon-button" type="button" aria-label={`Editar ${contact.name}`} onclick={() => openEdit(contact)}><Icon name="edit" size={17} /></button>{#if contact.active}<button class="icon-button" type="button" aria-label={`Archivar ${contact.name}`} onclick={() => remove(contact)}><Icon name="archive" size={17} /></button>{/if}</div></td>{/if}
      </tr>{/each}</tbody>
    </table></div>
  </section>
</PageState>

{#if showForm}
  <Modal labelledBy="contact-form-title" onClose={() => (showForm = false)}>
    <div class="vxp-modal-header"><div><h2 id="contact-form-title">{editing ? editing.name : `Nuevo ${singular}`}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" onclick={() => (showForm = false)}><Icon name="close" /></button></div>
    <Feedback {error} />
    <form onsubmit={preventDefault(submit)}>
      <div class="form-grid">
        <div class="field field-full"><label for="contact-name">Nombre</label><input id="contact-name" bind:value={form.name} required /></div>
        <div class="field"><label for="contact-email">Correo</label><input id="contact-email" type="email" bind:value={form.email} /></div>
        <div class="field"><label for="contact-phone">Teléfono</label><input id="contact-phone" type="tel" bind:value={form.phone} /></div>
      </div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" onclick={() => (showForm = false)}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : 'Guardar'}</button></div>
    </form>
  </Modal>
{/if}
