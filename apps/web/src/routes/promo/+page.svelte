<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '$lib/components/Icon.svelte';

  let scrollY = 0;

  onMount(() => {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => { if (!reduced.matches) scrollY = window.scrollY; };
    update();
    window.addEventListener('scroll', update, { passive: true });
    return () => window.removeEventListener('scroll', update);
  });
</script>

<svelte:head><title>VXP · Ventas e inventario portable</title><meta name="description" content="VXP reúne ventas, inventario y reportes en una arquitectura local, privada y sincronizable por LAN." /></svelte:head>

<div class="promo-page">
  <nav class="promo-nav" aria-label="Navegación del sitio"><a class="brand" href="/promo"><span class="brand-mark"><img src="/favicon.svg" alt="" /></span><span><strong>VXP</strong><small>Ventas e inventario</small></span></a><div class="promo-nav-links"><a href="#funciones">Funciones</a><a href="#arquitectura">Arquitectura</a><a href="#descargar">Descargar</a><a class="button button-primary button-small" href="/acceso">Abrir VXP <Icon name="arrow" size={16} /></a></div></nav>

  <main id="contenido">
  <header class="promo-hero">
    <div class="promo-hero-grid">
      <div class="parallax-layer" style={`transform:translateY(${scrollY * 0.025}px)`}><p class="eyebrow">Tu negocio, bajo control</p><h1>Menos planillas.<br /><span>Más claridad.</span></h1><p>VXP reúne productos, existencias, ventas y reportes en una aplicación portable; la PWA conserva operaciones offline y el backend funciona en tu LAN.</p><div class="promo-buttons"><a class="button button-primary" href="#arquitectura">Conocer la arquitectura <Icon name="arrow" size={18} /></a><a class="button button-secondary" href="#funciones">Ver funciones</a></div><p class="small" style="margin-top:1rem">PWA con caché y cola offline · build móvil nativo pendiente</p></div>
      <div class="promo-hero-art parallax-layer" style={`transform:translateY(${scrollY * -0.04}px)`} aria-hidden="true"><div class="promo-orb"></div><div class="promo-orb-small"></div><div class="promo-browser"><div class="browser-bar"><i></i><i></i><i></i></div><div class="browser-content"><div class="browser-side"><i></i><i></i><i></i><i></i></div><div class="browser-main"><span class="skeleton" style="width:45%"></span><span class="skeleton" style="width:80%;height:28px"></span><div class="stats-grid" style="grid-template-columns:repeat(2,1fr);gap:.6rem"><span class="skeleton" style="height:55px"></span><span class="skeleton" style="height:55px"></span><span class="skeleton" style="height:55px"></span><span class="skeleton" style="height:55px"></span></div><span class="skeleton" style="width:90%;height:70px"></span></div></div></div></div>
    </div>
  </header>

  <section class="promo-section" id="funciones"><p class="eyebrow">Todo en su lugar</p><h2>Lo esencial, sin complicaciones</h2><p>Herramientas pensadas para pequeños negocios que quieren orden sin pagar por otra suscripción.</p><div class="feature-grid"><article class="feature-card"><span class="state-icon"><Icon name="box" /></span><h3>Inventario que se actualiza solo</h3><p>Controla existencias, reservas y alertas de reposición con movimientos trazables.</p></article><article class="feature-card"><span class="state-icon"><Icon name="cart" /></span><h3>Ventas rápidas y claras</h3><p>Registra varias líneas por venta y consulta el historial sin perder el contexto.</p></article><article class="feature-card"><span class="state-icon"><Icon name="chart" /></span><h3>Decisiones con datos</h3><p>Reportes diarios, valor de inventario y exportaciones CSV para tus análisis.</p></article></div></section>

  <section class="promo-section" id="arquitectura"><p class="eyebrow">Diseñado para trabajar cerca</p><h2>Un backend local. Una red sin nube.</h2><p>El móvil primario mantiene el SQLite autoritativo; Desktop administra conexiones y la PWA conserva sus operaciones offline.</p><div class="promo-diagram"><div class="diagram-node"><strong>VXP Desktop</strong><small>Tauri · usuarios · QR · revocación</small></div><div class="diagram-node"><strong>Móvil primario</strong><small>Android · iOS · SQLite autoritativo</small></div><div class="diagram-node"><strong>LAN local</strong><small>Secundario · PWA · sin relay</small></div></div><img src="/images/vxp-architecture.svg" alt="Diagrama de arquitectura: Desktop administra el móvil primario autoritativo y los clientes se conectan por LAN" style="width:100%;margin-top:2rem;border-radius:1rem" /></section>

  <section class="promo-section" id="descargar"><div class="promo-cta"><p class="eyebrow" style="color:#a4d5f2">Empieza hoy</p><h2>Tu próximo pedido de inventario está más cerca</h2><p>Genera las compilaciones locales con las herramientas de desarrollo. Consulta la guía para Desktop, Android e iOS; las builds nativas de esta rama aún están pendientes. Sin tarjeta, sin relay y sin servicios de pago.</p><a class="button" href="https://github.com/rmdvcd/VXP" target="_blank" rel="noreferrer">Ver repositorio y guía de instalación <Icon name="arrow" size={18} /></a></div></section>

  </main>

  <footer class="promo-footer"><span>© 2026 VXP · Proyecto de código abierto</span><span>Privado por diseño · Disponible en español</span></footer>
</div>
