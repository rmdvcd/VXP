<script lang="ts">
  import { onMount } from 'svelte';
  import { pendingOfflineCount } from '#lib/api.ts';
  import { offlineCacheIsStale, offlineMetadata } from '#lib/offline.ts';
  import Icon from './Icon.svelte';

  let online = $state(true);
  let pending = $state(0);
  let stale = $state(false);
  let source = $state('');

  function refresh(): void {
    online = navigator.onLine;
    pending = pendingOfflineCount();
    stale = offlineCacheIsStale();
    source = offlineMetadata()?.source || '';
  }

  onMount(() => {
    refresh();
    window.addEventListener('online', refresh);
    window.addEventListener('offline', refresh);
    return () => {
      window.removeEventListener('online', refresh);
      window.removeEventListener('offline', refresh);
    };
  });

  let label = $derived(!online ? 'Sin conexión' : pending ? `${pending} pendientes` : stale ? 'Caché antiguo' : 'En línea');
  let tone = $derived(!online || pending || stale ? 'badge-warning' : 'badge-success');
  let icon = $derived(!online ? 'wifi-off' : pending || stale ? 'refresh' : 'wifi');
</script>

<span class="badge {tone} connection-status" title={source ? `Origen de caché: ${source}` : 'Estado de conexión y sincronización'} role="status">
  <Icon name={icon} size={14} /><span class="connection-label">{label}</span>
</span>
