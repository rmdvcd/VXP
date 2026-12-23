<script lang="ts">
  import { onMount } from 'svelte';
  import { pendingOfflineCount } from '$lib/api';
  import { offlineCacheIsStale, offlineMetadata } from '$lib/offline';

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

  $: label = !online ? 'Sin conexión · datos locales' : pending ? `${pending} pendiente(s)` : stale ? 'Caché antiguo' : 'En línea';
  $: tone = !online || pending || stale ? 'badge-warning' : 'badge-success';
</script>

<span class="badge {tone}" title={source ? `Origen de caché: ${source}` : 'Estado de conexión y sincronización'} role="status">{label}</span>
