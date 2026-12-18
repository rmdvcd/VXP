<script lang="ts">
  import { page } from '$app/stores';
</script>

<section class="state-card centered-state">
  <span class="state-icon">!</span>
  <p class="eyebrow">Error {$page.status}</p>
  <h1>No pudimos abrir esta página</h1>
  <p>{$page.error?.message || 'Inténtalo de nuevo desde el resumen.'}</p>
  <a class="button button-primary" href="/">Volver al resumen</a>
</section>
