<script lang="ts">
  import { onMount } from 'svelte';
  import { pendingOfflineCount } from '$lib/api';
  import { offlineCacheIsStale, offlineMetadata } from '$lib/offline';
  import Icon from './Icon.svelte';

  let online = true;
  let pending = 0;
  let stale = false;
  let source = '';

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

  $: label = !online ? 'Sin conexión' : pending ? `${pending} pendientes` : stale ? 'Caché antiguo' : 'En línea';
  $: tone = !online || pending || stale ? 'badge-warning' : 'badge-success';
  $: icon = !online ? 'wifi-off' : pending || stale ? 'refresh' : 'wifi';
</script>

<span class="badge {tone} connection-status" title={source ? `Origen de caché: ${source}` : 'Estado de conexión y sincronización'} role="status">
  <Icon name={icon} size={14} /><span class="connection-label">{label}</span>
</span>
