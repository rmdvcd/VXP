<script lang="ts">
  import { page } from '$app/stores';
</script>

<section class="state-card centered-state">
  <h1>Error {$page.status}</h1>
  <p>{$page.error?.message || 'Volver al panel.'}</p>
  <a class="button button-primary" href="/">Panel</a>
</section>
