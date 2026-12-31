<script lang="ts">
  import { user } from '#lib/session.ts';
  import { canManageCatalog, canManageUsers, canMonitor } from '#lib/authz.ts';
  import Icon from './Icon.svelte';
  import PageHeader from './PageHeader.svelte';
</script>

<svelte:head><title>Gestión · VXP</title></svelte:head>

<PageHeader title="Gestión del negocio">
  <span class="badge badge-primary">VXP</span>
</PageHeader>
<p class="intro">Administra el catálogo, el inventario, los clientes y los permisos desde la aplicación principal del negocio.</p>

<div class="dashboard-grid">
  {#if canManageCatalog($user)}
    <a class="vxp-card module-card" href="/productos">
      <Icon name="box" size={24} /><h2>Catálogo y productos</h2><p>Precios, existencias y datos de los productos.</p>
    </a>
    <a class="vxp-card module-card" href="/inventario">
      <Icon name="inventario" size={24} /><h2>Inventario</h2><p>Movimientos, reservas y transferencias entre sucursales.</p>
    </a>
    <a class="vxp-card module-card" href="/clientes">
      <Icon name="users" size={24} /><h2>Clientes</h2><p>Directorio comercial y datos de contacto.</p>
    </a>
  {/if}
  {#if canMonitor($user)}
    <a class="vxp-card module-card" href="/reportes">
      <Icon name="chart" size={24} /><h2>Reportes</h2><p>Indicadores, exportaciones y monitoreo del negocio.</p>
    </a>
  {/if}
  {#if canManageUsers($user)}
    <a class="vxp-card module-card" href="/usuarios">
      <Icon name="shield" size={24} /><h2>Usuarios y permisos</h2><p>Roles, módulos, sucursales y acceso de cada usuario.</p>
    </a>
    <a class="vxp-card module-card" href="/ajustes">
      <Icon name="settings" size={24} /><h2>Ajustes y respaldos</h2><p>Configuración, auditoría y recuperación de datos.</p>
    </a>
  {/if}
</div>

<style>
  .module-card { display: grid; gap: 8px; color: inherit; text-decoration: none; }
  .module-card h2, .module-card p { margin: 0; }
  .module-card p { color: var(--muted); }
  .module-card:hover { border-color: var(--primary); }
</style>
