<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createContact, deleteContact, listContacts, updateContact, type ContactKind } from '$lib/api';
  import { canManageCatalog } from '$lib/authz';
  import { errorMessage, formatDate } from '$lib/format';
  import { user } from '$lib/session';
  import type { Contact, ContactInput } from '$lib/types';
  import Feedback from './Feedback.svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import PageHeader from './PageHeader.svelte';
  import PageState from './PageState.svelte';

  export let kind: ContactKind;
  let contacts: Contact[] = [];
  let loading = true;
  let error = '';
  let success = '';
  let includeInactive = false;
  let showForm = false;
  let editing: Contact | null = null;
  let saving = false;
  let form: ContactInput = emptyForm();

  $: title = kind === 'customers' ? 'Clientes' : 'Proveedores';
  $: singular = kind === 'customers' ? 'cliente' : 'proveedor';
  $: canWrite = canManageCatalog($user?.role);

  function emptyForm(): ContactInput {
    return { name: '', email: '', phone: '' };
  }

  onMount(() => { void load(); });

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
      success = `${singular === 'cliente' ? 'Cliente' : 'Proveedor'} guardado.`;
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

<PageHeader eyebrow="Contactos comerciales" {title} description="Gestiona los contactos relacionados con ventas y órdenes de compra.">
  {#if canWrite}<button class="button button-primary" type="button" on:click={openCreate}><Icon name="plus" size={18} />Nuevo {singular}</button>{/if}
</PageHeader>

<Feedback {error} {success} />
<div class="section-header">
  <label class="row small"><input type="checkbox" bind:checked={includeInactive} on:change={load} />Incluir archivados</label>
  <span class="badge badge-primary">{contacts.length} registros</span>
</div>

<PageState {loading} {error} empty={contacts.length === 0} title={`No hay ${kind === 'customers' ? 'clientes' : 'proveedores'}`} message="Crea el primer contacto para empezar." on:retry={load}>
  <section class="vxp-card">
    <div class="table-wrap"><table>
      <thead><tr><th>Nombre</th><th>Contacto</th><th>Actualizado</th>{#if canWrite}<th><span class="sr-only">Acciones</span></th>{/if}</tr></thead>
      <tbody>{#each contacts as contact (contact.id)}<tr>
        <td data-label="Nombre"><strong>{contact.name}</strong><small>{contact.active ? 'Activo' : 'Archivado'}</small></td>
        <td data-label="Contacto">{contact.email || '—'}<small>{contact.phone || ''}</small></td>
        <td data-label="Actualizado">{formatDate(contact.updated_at)}</td>
        {#if canWrite}<td data-label="Acciones"><div class="row" style="justify-content:flex-end"><button class="icon-button" type="button" aria-label={`Editar ${contact.name}`} on:click={() => openEdit(contact)}><Icon name="edit" size={17} /></button>{#if contact.active}<button class="icon-button" type="button" aria-label={`Archivar ${contact.name}`} on:click={() => remove(contact)}><Icon name="trash" size={17} /></button>{/if}</div></td>{/if}
      </tr>{/each}</tbody>
    </table></div>
  </section>
</PageState>

{#if showForm}
  <Modal labelledBy="contact-form-title" on:close={() => (showForm = false)}>
    <div class="vxp-modal-header"><div><p class="eyebrow">{editing ? 'Editar contacto' : 'Nuevo contacto'}</p><h2 id="contact-form-title">{editing ? editing.name : `Nuevo ${singular}`}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" on:click={() => (showForm = false)}><Icon name="close" /></button></div>
    <Feedback {error} />
    <form on:submit|preventDefault={submit}>
      <div class="form-grid">
        <div class="field field-full"><label for="contact-name">Nombre</label><input id="contact-name" bind:value={form.name} required /></div>
        <div class="field"><label for="contact-email">Correo</label><input id="contact-email" type="email" bind:value={form.email} /></div>
        <div class="field"><label for="contact-phone">Teléfono</label><input id="contact-phone" type="tel" bind:value={form.phone} /></div>
      </div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" on:click={() => (showForm = false)}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : 'Guardar'}</button></div>
    </form>
  </Modal>
{/if}
