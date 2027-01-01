<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { user, signOut } from '#lib/session.ts';
  import { theme } from '#lib/theme.ts';
  import { canAccessPath, roleLabel } from '#lib/authz.ts';
  import { currencyPreference } from '#lib/currency.ts';
  import { detailMode, syncDetailMode } from '#lib/detailMode.ts';
  import { adjacentPath, classifySwipe, type SwipePoints } from '#lib/navigation.ts';
  import { pendingOfflineCount } from '#lib/api.ts';
  import ConnectionStatus from './ConnectionStatus.svelte';
  import BranchSelector from './BranchSelector.svelte';
  import CurrencySelector from './CurrencySelector.svelte';
  import DetailModeSelector from './DetailModeSelector.svelte';
  import Icon from './Icon.svelte';
  interface Props {
    children?: import('svelte').Snippet;
  }

  let { children }: Props = $props();

  const pwaLinks = [
    { href: '/', label: 'Panel', icon: 'home' },
    { href: '/productos', label: 'Productos', icon: 'box' },
    { href: '/ventas', label: 'Ventas', icon: 'cart' },
    { href: '/inventario', label: 'Inventario', icon: 'inventory' },
    { href: '/clientes', label: 'Clientes', icon: 'users' },
    { href: '/operaciones', label: 'Operaciones', icon: 'settings' },
    { href: '/papelera', label: 'Papelera', icon: 'trash' },
    { href: '/reportes', label: 'Reportes', icon: 'chart' },
    { href: '/sistema', label: 'Sistema', icon: 'respaldo' },
    { href: '/usuarios', label: 'Usuarios', icon: 'shield' },
    { href: '/ajustes', label: 'Ajustes', icon: 'settings' }
  ];
  let menuOpen = $state(false);
  let swipeStart: SwipePoints | null = null;
  let currentPath = $derived(page.url.pathname);
  let visibleLinks = $derived(pwaLinks.filter((link) =>
    canAccessPath(link.href, $user)
  ));
  let bottomLinks = $derived(visibleLinks.filter((link) =>
    ['/', '/productos', '/ventas', '/inventario', '/reportes'].includes(link.href)
  ));
  function hrefFor(link: { href: string }): string {
    return link.href;
  }
  $effect(() => {
    if (currentPath) {
      menuOpen = false;
      syncDetailMode(currentPath);
    }
  });

  function horizontalMobile(): boolean {
    return typeof window !== 'undefined' && window.innerWidth >= 600 && window.innerWidth > window.innerHeight;
  }

  function touchStart(event: TouchEvent): void {
    const touch = event.touches[0];
    swipeStart = touch ? { startX: touch.clientX, startY: touch.clientY, endX: touch.clientX, endY: touch.clientY } : null;
  }

  function touchEnd(event: TouchEvent): void {
    const start = swipeStart;
    const touch = event.changedTouches[0];
    swipeStart = null;
    if (!start || !touch || !horizontalMobile()) return;
    const target = event.target instanceof Element ? event.target : null;
    const interactive = target?.closest('input, textarea, select, button, a, table, .table-wrap, [data-no-swipe]');
    const points = { ...start, endX: touch.clientX, endY: touch.clientY };
    const action = classifySwipe(points, menuOpen, true);
    const edgeGesture = points.startX <= 64 && Math.abs(points.endX - points.startX) >= 60;
    if (interactive && !edgeGesture) return;
    if (action === 'open-menu' || action === 'close-menu') {
      menuOpen = action === 'open-menu';
      return;
    }
    if (action !== 'next' && action !== 'previous') return;
    const destination = adjacentPath(visibleLinks.map((link) => link.href), currentPath, action);
    if (destination) {
      menuOpen = false;
      void goto(destination);
    }
  }

  async function leave(): Promise<void> {
    const pending = pendingOfflineCount();
    if (pending > 0 && !window.confirm('Hay operaciones pendientes. ¿Cerrar sesión?')) return;
    await signOut({ discardOffline: pending === 0 });
    await goto('/acceso');
  }
</script>

<a class="skip-link" href="#main-content">Saltar al contenido</a>
<div class="app-shell" role="group" aria-label="Contenido de VXP" ontouchstart={touchStart} ontouchend={touchEnd}>
  <aside class="sidebar" aria-label="Navegación principal">
    <a class="brand" href="/" aria-label="VXP, ir al panel"><span class="brand-mark"><img src="/favicon.svg" alt="" /></span><strong>VXP</strong></a>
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
      <CurrencySelector />
      <DetailModeSelector path={currentPath} />
      <div class="topbar-title"><strong>{visibleLinks.find((link) => link.href === currentPath)?.label || 'VXP'}</strong></div>
      <div class="topbar-actions">
        <BranchSelector />
        <ConnectionStatus />
        <span class="system-theme-indicator" title="El tema sigue el sistema operativo" aria-label="Tema del sistema">
          <Icon name={$theme === 'dark' ? 'moon' : 'sun'} size={17} />
        </span>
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
      <button class="mobile-nav-backdrop" type="button" aria-label="Cerrar menú" onclick={() => (menuOpen = false)}></button>
      <nav id="mobile-navigation" class="mobile-nav" aria-label="Navegación móvil">
        <div class="mobile-nav-heading"><strong>Menú principal</strong><button class="icon-button" type="button" aria-label="Cerrar menú" onclick={() => (menuOpen = false)}><Icon name="close" /></button></div>
        {#each visibleLinks as link}
          <a href={hrefFor(link)} class={currentPath === link.href ? 'active' : ''} aria-current={currentPath === link.href ? 'page' : undefined}><Icon name={link.icon} />{link.label}</a>
        {/each}
        <span class="swipe-hint">Desliza hacia la izquierda para cerrar o cambiar de pantalla.</span>
      </nav>
    {/if}

    <nav class="mobile-bottom-nav" aria-label="Navegación inferior">
      {#each bottomLinks as link}
        <a href={hrefFor(link)} class={currentPath === link.href ? 'active' : ''} aria-current={currentPath === link.href ? 'page' : undefined}>
          <Icon name={link.icon} size={19} /><span>{link.label === 'Panel' ? 'Inicio' : link.label}</span>
        </a>
      {/each}
    </nav>

    <main id="main-content" tabindex="-1" data-detail-mode={$detailMode}>
      {#key `${currentPath}:${$currencyPreference.selected}:${$currencyPreference.rates.USD}:${$currencyPreference.rates.EUR}`}
        <div class="page-content">{@render children?.()}</div>
      {/key}
    </main>
  </div>
</div>
