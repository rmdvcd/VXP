<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { user, signOut } from '#lib/session.ts';
  import { theme, toggleTheme } from '#lib/theme.ts';
  import { canAccessPath, roleLabel } from '#lib/authz.ts';
  import type { AppMode } from '#lib/appMode.ts';
  import { pendingOfflineCount } from '#lib/api.ts';
  import ConnectionStatus from './ConnectionStatus.svelte';
  import BranchSelector from './BranchSelector.svelte';
  import Icon from './Icon.svelte';
  interface Props {
    children?: import('svelte').Snippet;
    mode?: AppMode;
  }

  let { children, mode = 'pwa' }: Props = $props();

  const pwaLinks = [
    { href: '/', label: 'Panel', icon: 'dashboard' },
    { href: '/productos', label: 'Productos', icon: 'box' },
    { href: '/ventas', label: 'Ventas', icon: 'cart' },
    { href: '/inventario', label: 'Inventario', icon: 'arrow' },
    { href: '/clientes', label: 'Clientes', icon: 'users' },
    { href: '/reportes', label: 'Reportes', icon: 'chart' },
    { href: '/usuarios', label: 'Usuarios', icon: 'shield' },
    { href: '/ajustes', label: 'Ajustes', icon: 'settings' }
  ];
  const desktopLinks = [
    { href: '/', label: 'Gestión', icon: 'dashboard' },
    { href: '/productos', label: 'Catálogo', icon: 'box' },
    { href: '/inventario', label: 'Inventario', icon: 'arrow' },
    { href: '/clientes', label: 'Clientes', icon: 'users' },
    { href: '/reportes', label: 'Reportes', icon: 'chart' },
    { href: '/usuarios', label: 'Usuarios', icon: 'shield' },
    { href: '/ajustes', label: 'Ajustes', icon: 'settings' }
  ];

  let menuOpen = $state(false);
  let currentPath = $derived(page.url.pathname);
  let visibleLinks = $derived((mode === 'desktop' ? desktopLinks : pwaLinks).filter((link) =>
    canAccessPath(link.href, $user, mode === 'desktop')
  ));
  function hrefFor(link: { href: string }): string {
    return mode === 'desktop' ? `${link.href}?app=desktop` : link.href;
  }
  $effect(() => {
    if (currentPath) menuOpen = false;
  });

  async function leave(): Promise<void> {
    const pending = pendingOfflineCount();
    if (pending > 0 && !window.confirm('Hay operaciones pendientes. ¿Cerrar sesión?')) return;
    await signOut({ discardOffline: pending === 0 });
    await goto('/acceso');
  }
</script>

<a class="skip-link" href="#main-content">Saltar al contenido</a>
<div class="app-shell">
  <aside class="sidebar" aria-label="Navegación principal">
    <a class="brand" href={mode === 'desktop' ? '/?app=desktop' : '/'} aria-label="VXP, ir al panel"><span class="brand-mark"><img src="/favicon.svg" alt="" /></span><strong>VXP</strong></a>
    <nav class="side-nav">
      {#each visibleLinks as link}
        <a href={hrefFor(link)} class={currentPath === link.href ? 'active' : ''} aria-current={currentPath === link.href ? 'page' : undefined}>
          <Icon name={link.icon} /><span>{link.label}</span>
        </a>
      {/each}
    </nav>
  </aside>

  <div class="app-main">
    <header class="topbar">
      <button class="icon-button menu-button" type="button" aria-label={menuOpen ? 'Cerrar menú' : 'Abrir menú'} aria-expanded={menuOpen} aria-controls="mobile-navigation" onclick={() => (menuOpen = !menuOpen)}>
        <Icon name={menuOpen ? 'close' : 'menu'} />
      </button>
      <div class="topbar-title"><strong>{visibleLinks.find((link) => link.href === currentPath)?.label || 'VXP'}</strong></div>
      <div class="topbar-actions">
        <BranchSelector />
        <ConnectionStatus />
        <button class="icon-button" type="button" aria-label={$theme === 'dark' ? 'Tema claro' : 'Tema oscuro'} onclick={toggleTheme}><Icon name={$theme === 'dark' ? 'sun' : 'moon'} /></button>
        {#if $user}
          <div class="user-chip" title={$user.username}>
            <span class="avatar">{$user.username.slice(0, 1).toUpperCase()}</span>
            <span class="user-details"><strong>{$user.username}</strong><small>{roleLabel($user.role)}</small></span>
          </div>
          <button class="icon-button logout-button" type="button" aria-label="Cerrar sesión" onclick={leave}><Icon name="logout" /></button>
        {:else}
          <a class="button button-ghost button-small" href="/acceso">Entrar</a>
        {/if}
      </div>
    </header>

    {#if menuOpen}
      <nav id="mobile-navigation" class="mobile-nav" aria-label="Navegación móvil">
        {#each visibleLinks as link}
          <a href={hrefFor(link)} class={currentPath === link.href ? 'active' : ''} aria-current={currentPath === link.href ? 'page' : undefined}><Icon name={link.icon} />{link.label}</a>
        {/each}
      </nav>
    {/if}

    <main id="main-content" tabindex="-1">{@render children?.()}</main>
  </div>
</div>
