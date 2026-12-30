<script lang="ts">
  import type { Permission } from '#lib/types.ts';
  import { permissionLabel } from '#lib/authz.ts';

  interface Props {
    value: Permission[];
    onChange: (value: Permission[]) => void;
    disabled?: boolean;
  }
  let { value, onChange, disabled = false }: Props = $props();

  const options: { id: Permission; description: string }[] = [
    { id: 'administration', description: 'Usuarios, sucursales, auditoría y respaldos' },
    { id: 'management', description: 'Catálogo, clientes e inventario' },
    { id: 'sales', description: 'Punto de venta y operaciones de ventas' },
    { id: 'monitoring', description: 'Consultas, reportes y monitoreo' }
  ];

  function toggle(permission: Permission): void {
    if (disabled) return;
    onChange(value.includes(permission)
      ? value.filter((item) => item !== permission)
      : [...value, permission]);
  }
</script>

<fieldset class="permission-picker" disabled={disabled}>
  <legend>Permisos de módulos</legend>
  <p class="field-hint">Selección vacía: el usuario no tendrá acceso operativo.</p>
  {#each options as option}
    <label class="permission-option">
      <input
        type="checkbox"
        checked={value.includes(option.id)}
        disabled={disabled}
        onchange={() => toggle(option.id)}
      />
      <span><strong>{permissionLabel(option.id)}</strong><small>{option.description}</small></span>
    </label>
  {/each}
</fieldset>

<style>
  .permission-picker { display: grid; gap: 8px; margin: 0; padding: 12px; border: 1px solid var(--border); border-radius: 10px; }
  .permission-picker legend { padding: 0 4px; font-weight: 600; }
  .permission-option { display: flex; gap: 9px; align-items: flex-start; cursor: pointer; }
  .permission-option input { margin-top: 4px; accent-color: var(--primary); }
  .permission-option span { display: grid; gap: 2px; }
  .permission-option small { color: var(--muted); }
</style>
