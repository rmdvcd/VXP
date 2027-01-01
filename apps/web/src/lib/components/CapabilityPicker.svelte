<script lang="ts">
  import type { Capability } from '#lib/types.ts';
  import { CAPABILITY_LABELS, isDeveloperOnlyCapability } from '#lib/authz.ts';

  interface Props {
    value: Capability[];
    onChange: (value: Capability[]) => void;
    disabled?: boolean;
    developerOnly?: boolean;
  }
  let { value, onChange, disabled = false, developerOnly = false }: Props = $props();

  const groups: { title: string; capabilities: Capability[] }[] = [
    { title: 'Panel, inventarios y movimientos', capabilities: ['panel_read', 'inventory_read', 'movements_read'] },
    { title: 'Productos e inventario', capabilities: ['products_write', 'products_trash', 'products_purge', 'stock_write', 'stock_clear', 'stock_adjust', 'movements_write', 'movements_purge'] },
    { title: 'Ventas y cuadre', capabilities: ['sales_write', 'cash_read', 'cash_write', 'cash_reopen'] },
    { title: 'Precios, informes y finanzas', capabilities: ['price_history_read', 'reports_read', 'accounting_read', 'accounting_write', 'fx_manage'] },
    { title: 'Clientes, fiados y costos', capabilities: ['customers_read', 'customers_write', 'cost_sheets_read', 'cost_sheets_write'] },
    { title: 'Administración y seguridad', capabilities: ['users_manage', 'settings_manage', 'system_health_read', 'audit_read', 'backup_create', 'backup_restore', 'license_manage', 'license_delete'] }
  ];

  function toggle(capability: Capability): void {
    if (disabled || (developerOnly && isDeveloperOnlyCapability(capability) && !value.includes(capability))) return;
    onChange(value.includes(capability)
      ? value.filter((item) => item !== capability)
      : [...value, capability]);
  }
</script>

<fieldset class="permission-picker" disabled={disabled}>
  <legend>Permisos de la matriz</legend>
  <p class="field-hint">Consulta y escritura se conceden por separado. Una selección vacía no concede acceso operativo.{#if developerOnly} Las funciones reservadas a Admin no se pueden delegar.{/if}</p>
  {#each groups as group}
    <section class="permission-group">
      <h3>{group.title}</h3>
      {#each group.capabilities as capability}
        <label class="permission-option">
          <input
            type="checkbox"
            checked={value.includes(capability)}
            disabled={disabled || (developerOnly && isDeveloperOnlyCapability(capability) && !value.includes(capability))}
            onchange={() => toggle(capability)}
          />
          <span>{CAPABILITY_LABELS[capability]}{#if developerOnly && isDeveloperOnlyCapability(capability)} (solo Admin){/if}</span>
        </label>
      {/each}
    </section>
  {/each}
</fieldset>

<style>
  .permission-picker { display: grid; gap: 12px; margin: 0; padding: 12px; border: 1px solid var(--border); border-radius: 10px; max-height: 32rem; overflow: auto; }
  .permission-picker legend { padding: 0 4px; font-weight: 600; }
  .permission-group { display: grid; gap: 7px; }
  .permission-group h3 { margin: 0; font-size: .85rem; color: var(--muted); }
  .permission-option { display: flex; gap: 9px; align-items: flex-start; cursor: pointer; }
  .permission-option input { margin-top: 4px; accent-color: var(--primary); }
</style>
