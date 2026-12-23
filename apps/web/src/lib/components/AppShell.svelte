<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/stores';
  import { user, signOut } from '$lib/session';
  import { initTheme, theme, toggleTheme } from '$lib/theme';
  import Icon from './Icon.svelte';

  const links = [
    { href: '/', label: 'Resumen', icon: 'dashboard' },
    { href: '/productos', label: 'Productos', icon: 'box' },
    { href: '/ventas', label: 'Ventas', icon: 'cart' },
    { href: '/reportes', label: 'Reportes', icon: 'chart' },
    { href: '/ajustes', label: 'Ajustes', icon: 'settings' }
  ];

  let menuOpen = false;
  let currentPath = '/';
  $: currentPath = $page.url.pathname;
  $: if (currentPath) menuOpen = false;

  onMount(() => initTheme());

  async function leave(): Promise<void> {
    await signOut();
    await goto('/acceso');
  }
</script>

<a class="skip-link" href="#main-content">Saltar al contenido</a>
<div class="app-shell">
  <aside class="sidebar" aria-label="Navegación principal">
    <a class="brand" href="/" aria-label="VXP, ir al resumen">
      <span class="brand-mark"><img src="/favicon.svg" alt="" /></span>
      <span><strong>VXP</strong><small>Ventas e inventario</small></span>
    </a>
    <nav class="side-nav">
      {#each links as link}
        <a
          href={link.href}
          class:active={currentPath === link.href}
          aria-current={currentPath === link.href ? 'page' : undefined}
        >
          <Icon name={link.icon} />
          <span>{link.label}</span>
        </a>
      {/each}
    </nav>
    <div class="sidebar-footer">
      <a href="/promo" class="promo-link"><span class="promo-dot"></span> Sitio promocional</a>
      <p>Local · privado · LAN</p>
    </div>
  </aside>

  <div class="app-main">
    <header class="topbar">
      <button class="icon-button menu-button" type="button" aria-label={menuOpen ? 'Cerrar menú' : 'Abrir menú'} aria-expanded={menuOpen} aria-controls="mobile-navigation" on:click={() => (menuOpen = !menuOpen)}>
        <Icon name={menuOpen ? 'close' : 'menu'} />
      </button>
      <div class="topbar-title">
        <span class="eyebrow">Espacio de trabajo</span>
        <strong>{links.find((link) => link.href === currentPath)?.label || 'VXP'}</strong>
      </div>
      <div class="topbar-actions">
        <button class="icon-button" type="button" aria-label={$theme === 'dark' ? 'Activar tema claro' : 'Activar tema oscuro'} title={$theme === 'dark' ? 'Tema claro' : 'Tema oscuro'} on:click={toggleTheme}>
          <Icon name={$theme === 'dark' ? 'sun' : 'moon'} />
        </button>
        {#if $user}
          <div class="user-chip" title={$user.username}>
            <span class="avatar">{$user.username.slice(0, 1).toUpperCase()}</span>
            <span class="user-details"><strong>{$user.username}</strong><small>{$user.role}</small></span>
          </div>
          <button class="icon-button logout-button" type="button" aria-label="Cerrar sesión" title="Cerrar sesión" on:click={leave}>
            <Icon name="logout" />
          </button>
        {:else}
          <a class="button button-ghost button-small" href="/acceso">Entrar</a>
        {/if}
      </div>
    </header>

    {#if menuOpen}
      <nav id="mobile-navigation" class="mobile-nav" aria-label="Navegación móvil">
        {#each links as link}
          <a href={link.href} class:active={currentPath === link.href} aria-current={currentPath === link.href ? 'page' : undefined}><Icon name={link.icon} />{link.label}</a>
        {/each}
      </nav>
    {/if}

    <main id="main-content" tabindex="-1">
      <slot />
    </main>
  </div>
</div>
