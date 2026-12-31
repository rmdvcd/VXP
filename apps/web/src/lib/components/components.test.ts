import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet, tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { user } from '#lib/session.ts';
import { clearOfflineData } from '#lib/offline.ts';
import { setTheme } from '#lib/theme.ts';
import AppShell from './AppShell.svelte';
import ConnectionStatus from './ConnectionStatus.svelte';
import ContactsPage from './ContactsPage.svelte';
import Feedback from './Feedback.svelte';
import Icon from './Icon.svelte';
import ManagementDashboard from './ManagementDashboard.svelte';
import Modal from './Modal.svelte';
import PageHeader from './PageHeader.svelte';
import PageState from './PageState.svelte';
import SalesChart from './SalesChart.svelte';

const content = () => createRawSnippet(() => ({ render: () => '<p>Contenido de prueba</p>' }));

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

describe('componentes compartidos', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
    user.set(null);
    setTheme('dark');
    Object.defineProperty(window.navigator, 'onLine', { configurable: true, value: true });
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(json([])));
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('renderiza iconos, feedback, encabezados y gráfico vacío o con datos', () => {
    const icon = render(Icon, { name: 'dashboard', size: 24 });
    expect(icon.container.querySelector('svg')).toHaveAttribute('width', '24');
    icon.unmount();
    const fallback = render(Icon, { name: 'desconocido' });
    expect(fallback.container.querySelector('path')).toBeInTheDocument();
  });

  it('muestra errores y confirmaciones', () => {
    render(Feedback, { error: 'No se pudo guardar', success: 'Guardado' });
    expect(screen.getByRole('alert')).toHaveTextContent('No se pudo guardar');
    expect(screen.getByRole('status')).toHaveTextContent('Guardado');
  });

  it('usa snippets para el encabezado y el gráfico', () => {
    render(PageHeader, { title: 'Productos', children: content() });
    expect(screen.getByRole('heading', { name: 'Productos' })).toBeInTheDocument();
    expect(screen.getByText('Contenido de prueba')).toBeInTheDocument();
    cleanup();
    const empty = render(SalesChart);
    expect(empty.getByText('Sin ventas en este periodo')).toBeInTheDocument();
    empty.unmount();
    const chart = render(SalesChart, { days: [{ label: 'Lun', total: 1250 }, { label: 'Mar', total: 0 }] });
    expect(chart.container.querySelectorAll('circle')).toHaveLength(2);
    expect(chart.getByRole('img')).toHaveAttribute('aria-label', expect.stringContaining('Lun'));
  });

  it('gestiona los estados de PageState y el reintento', async () => {
    const retry = vi.fn();
    const loading = render(PageState, { loading: true });
    expect(loading.container.querySelector('[aria-busy="true"]')).toBeInTheDocument();
    loading.unmount();
    const failure = render(PageState, { error: 'Fallo', onRetry: retry });
    await fireEvent.click(screen.getByRole('button', { name: 'Reintentar' }));
    expect(retry).toHaveBeenCalledOnce();
    failure.unmount();
    const empty = render(PageState, { empty: true, title: 'Sin datos' });
    expect(empty.getByText('Sin datos')).toBeInTheDocument();
  });

  it('cierra el modal con Escape y con el fondo', async () => {
    const close = vi.fn();
    const modal = render(Modal, { labelledBy: 'modal-title', onClose: close, compact: true, children: content() });
    expect(screen.getByRole('dialog')).toHaveClass('compact');
    await fireEvent.keyDown(document, { key: 'Escape' });
    expect(close).toHaveBeenCalledOnce();
    await fireEvent.click(modal.container.querySelector('.vxp-modal-backdrop')!);
    expect(close).toHaveBeenCalledTimes(2);
  });

  it('muestra el estado de conexión y el shell con navegación', () => {
    Object.defineProperty(window.navigator, 'onLine', { configurable: true, value: false });
    render(ConnectionStatus);
    expect(screen.getByRole('status')).toHaveTextContent('Sin conexión');
    cleanup();
    render(AppShell, { children: content() });
    expect(screen.getByRole('navigation', { name: 'Navegación inferior' })).toBeInTheDocument();
    expect(screen.getByText('Contenido de prueba')).toBeInTheDocument();
  });

  it('carga contactos y abre el formulario accessible', async () => {
    user.set({ id: 'user-1', username: 'admin', role: 'admin', active: true });
    render(ContactsPage, { kind: 'customers' });
    const create = await screen.findByRole('button', { name: 'Nuevo cliente' });
    await fireEvent.click(create);
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByLabelText('Nombre')).toBeInTheDocument();
  });

  it('cubre todas las variantes del icono y el fallback', () => {
    const names = ['dashboard', 'box', 'cart', 'chart', 'users', 'truck', 'shopping-bag', 'shield', 'settings', 'sun', 'moon', 'menu', 'logout', 'plus', 'search', 'download', 'upload', 'qr', 'arrow', 'close', 'edit', 'trash', 'archive', 'wifi', 'wifi-off', 'refresh', 'alert', 'check', 'unknown'];
    for (const name of names) {
      const icon = render(Icon, { name });
      expect(icon.container.querySelector('svg')).toBeInTheDocument();
      icon.unmount();
    }
  });

  it('abre la navegación móvil y ofrece detalle y moneda sin fuerza manual de tema', async () => {
    user.set({ id: 'user-1', username: 'admin', role: 'admin', active: true });
    render(AppShell, { children: content() });
    await fireEvent.click(screen.getByRole('button', { name: 'Abrir menú' }));
    expect(screen.getByRole('navigation', { name: 'Navegación móvil' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Detalle de la pantalla' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Moneda de visualización' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Tema claro' })).not.toBeInTheDocument();
  });

  it('admite snippets nombrados y contenido predeterminado en PageState', () => {
    const loadingContent = createRawSnippet(() => ({ render: () => '<span>Cargando personalizado</span>' }));
    const loading = render(PageState, { loading: true, loadingContent });
    expect(loading.getByText('Cargando personalizado')).toBeInTheDocument();
    loading.unmount();
    const errorContent = createRawSnippet(() => ({ render: () => '<span>Error personalizado</span>' }));
    const failure = render(PageState, { error: 'Fallo', errorContent });
    expect(failure.getByText('Error personalizado')).toBeInTheDocument();
    failure.unmount();
    const emptyContent = createRawSnippet(() => ({ render: () => '<span>Vacío personalizado</span>' }));
    const empty = render(PageState, { empty: true, emptyContent });
    expect(empty.getByText('Vacío personalizado')).toBeInTheDocument();
    empty.unmount();
    render(PageState, { children: content() });
    expect(screen.getByText('Contenido de prueba')).toBeInTheDocument();
  });

  it('mantiene el trap de foco del modal', async () => {
    const buttons = createRawSnippet(() => ({ render: () => '<div><button>Primero</button><button>Último</button></div>' }));
    render(Modal, { labelledBy: 'modal-title', onClose: vi.fn(), children: buttons });
    await tick();
    const first = screen.getByRole('button', { name: 'Primero' });
    const last = screen.getByRole('button', { name: 'Último' });
    last.focus();
    await fireEvent.keyDown(document, { key: 'Tab' });
    expect(first).toHaveFocus();
    await fireEvent.keyDown(document, { key: 'Tab', shiftKey: true });
    expect(last).toHaveFocus();
  });

  it('dibuja un solo punto y el estado sin ingresos', () => {
    const single = render(SalesChart, { days: [{ label: 'Único', total: 100 }] });
    expect(single.container.querySelectorAll('circle')).toHaveLength(1);
    single.unmount();
    const zero = render(SalesChart, { days: [{ label: 'Cero', total: 0 }] });
    expect(zero.getByText('Sin ventas en este periodo')).toBeInTheDocument();
  });

  it('muestra en Gestión solo los módulos permitidos y sus iconos semánticos', async () => {
    user.set({ id: 'user-1', username: 'admin', role: 'admin', active: true });
    const admin = render(ManagementDashboard);
    expect(admin.getByRole('link', { name: /Catálogo y productos/ })).toHaveAttribute('href', '/productos');
    expect(admin.getByRole('link', { name: /Inventario/ }).querySelector('svg')).toHaveAttribute('data-icon-name', 'inventario');
    expect(admin.getByRole('link', { name: /Reportes/ })).toBeInTheDocument();
    expect(admin.getByRole('link', { name: /Usuarios y permisos/ })).toBeInTheDocument();
    expect(admin.getByRole('link', { name: /Ajustes y respaldos/ })).toBeInTheDocument();
    admin.unmount();

    user.set({ id: 'user-2', username: 'lector', role: 'reader', active: true, permissions: [] });
    const reader = render(ManagementDashboard);
    expect(reader.container.querySelectorAll('.module-card')).toHaveLength(0);
    reader.unmount();

    user.set({ id: 'user-3', username: 'operador', role: 'operator', active: true });
    const operator = render(ManagementDashboard);
    expect(operator.container.querySelectorAll('.module-card')).toHaveLength(1);
    expect(operator.getByRole('link', { name: /Reportes/ })).toBeInTheDocument();
  });
});
