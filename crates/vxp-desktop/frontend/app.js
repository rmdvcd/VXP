const $ = (id) => document.getElementById(id);

const state = {
  connections: [],
  selected: null,
  section: 'server',
  logs: [],
  logConnection: null,
  logsTimer: null,
  logsLoading: false,
  busy: false,
  configDirty: false,
  configId: null,
};

function invoke(command, args = {}) {
  if (!window.__TAURI__?.core?.invoke) {
    return Promise.reject(new Error('La integración de escritorio no está disponible.'));
  }
  return window.__TAURI__.core.invoke(command, args);
}

function errorMessage(error) {
  if (typeof error === 'string') return error;
  return error?.message || String(error || 'No se pudo completar la acción.');
}

function createIcon(name, size = 18) {
  return window.VXPIcons?.createIcon(name, size) ?? null;
}

function prependIcon(element, name, size = 18) {
  const icon = createIcon(name, size);
  if (icon) element.prepend(icon);
}

function setStatus(message, tone = 'info') {
  const element = $('status');
  element.className = `status-message ${tone}`;
  element.replaceChildren();
  const iconName = tone === 'error' ? 'error' : tone === 'success' ? 'confirmar' : 'informacion';
  prependIcon(element, iconName, 16);
  element.append(document.createTextNode(message));
}

function selectedConnection() {
  return state.connections.find((connection) => connection.id === state.selected) || null;
}

function activeConnection() {
  const connection = selectedConnection();
  return connection?.active ? connection : null;
}

function activeValue(connection, field) {
  if (!connection) return undefined;
  const activeField = `active_${field}`;
  return connection[activeField] === undefined ? connection[field] : connection[activeField];
}

function hasPendingConfig(connection) {
  if (!connection) return false;
  const roleChanged = connection.configured_role && connection.configured_role !== connection.role;
  return Boolean(
    roleChanged ||
    connection.listen !== activeValue(connection, 'listen') ||
    connection.server_url !== activeValue(connection, 'server_url') ||
    connection.allow_lan !== activeValue(connection, 'allow_lan'),
  );
}

function updateRoleFields(prefix) {
  const role = $(`${prefix}-role`).value;
  const secondary = role === 'secondary';
  $(`${prefix}-server-field`).hidden = !secondary;
  $(`${prefix}-server-url`).required = secondary;
}

function configFromForm(prefix) {
  const role = $(`${prefix}-role`).value;
  return {
    role,
    listen: $(`${prefix}-listen`).value.trim(),
    server_url: role === 'secondary' ? $(`${prefix}-server-url`).value.trim() : null,
    allow_lan: $(`${prefix}-allow-lan`).checked,
  };
}

function renderSummary() {
  const connection = selectedConnection();
  const active = activeConnection();
  const activeCount = state.connections.filter((item) => item.active).length;
  $('active-count').textContent = `${activeCount} activa${activeCount === 1 ? '' : 's'}`;
  $('server-status').textContent = active
    ? 'En ejecución'
    : connection
      ? 'Conexión detenida'
      : state.connections.length
        ? 'Hay servidores registrados'
        : 'Sin iniciar';
  $('server-detail').textContent = connection
    ? `Conexión #${connection.id} · ${connection.role_label}`
    : state.connections.length
      ? 'Selecciona una conexión para ver el resumen.'
      : 'Inicia una conexión para ver su estado.';
  $('selected-role').textContent = connection
    ? `#${connection.id} · ${connection.role_label}`
    : 'Ninguna';
  $('selected-address').textContent = connection?.url || 'Selecciona una conexión activa.';
  $('selected-listen').textContent = connection ? activeValue(connection, 'listen') || '—' : '—';
  const roleChanged = connection?.configured_role && connection.configured_role !== connection.role;
  $('selected-mode').textContent = roleChanged
    ? `Rol configurado: ${connection.configured_role_label || connection.configured_role}; reinicia para aplicarlo.`
    : hasPendingConfig(connection)
      ? 'Hay cambios guardados; reinicia la conexión para aplicarlos.'
      : activeValue(connection, 'allow_lan')
        ? 'Acceso desde LAN habilitado.'
        : 'Acceso local de forma predeterminada.';
  $('users-status').textContent = active ? 'Disponible en el panel' : 'Requiere una conexión activa';
  $('users-detail').textContent = active
    ? `La conexión #${active.id} está activa. Abre Usuarios para consultar el estado y la gestión con sus permisos existentes.`
    : 'Inicia o selecciona una conexión activa para abrir el panel de Usuarios.';

  for (const id of ['open-settings', 'open-users-short', 'open-panel', 'open-settings-selected', 'open-users-management']) {
    $(id).disabled = !active;
  }
  $('save-config').disabled = !connection;
  $('restart-connection').disabled = !connection;
  $('stop-connection').disabled = !active;
}

function renderConnectionPicker() {
  const picker = $('connection-picker');
  picker.replaceChildren();
  if (!state.connections.length) {
    const option = document.createElement('option');
    option.value = '';
    option.textContent = 'No hay conexiones';
    picker.append(option);
    picker.disabled = true;
    $('connections-summary').textContent = 'No hay conexiones.';
    return;
  }
  picker.disabled = false;
  for (const connection of state.connections) {
    const option = document.createElement('option');
    option.value = String(connection.id);
    option.textContent = `#${connection.id} · ${connection.role_label} · ${connection.active ? 'activa' : 'detenida'}`;
    picker.append(option);
  }
  if (state.selected != null) picker.value = String(state.selected);
  const activeCount = state.connections.filter((connection) => connection.active).length;
  $('connections-summary').textContent = `${activeCount} de ${state.connections.length} activas.`;
}

function addAction(container, label, className, action, disabled = false, icon = '') {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = className;
  button.textContent = label;
  button.disabled = disabled;
  if (icon) prependIcon(button, icon, 16);
  button.addEventListener('click', action);
  container.append(button);
}

function renderConnectionList() {
  const list = $('connections-list');
  list.replaceChildren();
  if (!state.connections.length) {
    const empty = document.createElement('div');
    empty.className = 'empty-state card';
    const text = document.createElement('p');
    text.textContent = 'Todavía no hay servidores registrados en este Desktop.';
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'button secondary compact';
    button.textContent = 'Ir a Estado del servidor';
    prependIcon(button, 'inicio', 16);
    button.addEventListener('click', () => setSection('server'));
    empty.append(text, button);
    list.append(empty);
    return;
  }

  const connections = [...state.connections].sort(
    (left, right) => Number(right.active) - Number(left.active) || right.id - left.id,
  );
  for (const connection of connections) {
    const card = document.createElement('article');
    card.className = `connection-card${connection.active ? ' is-active' : ''}`;
    const heading = document.createElement('div');
    heading.className = 'connection-card-heading';
    const title = document.createElement('div');
    const name = document.createElement('h3');
    name.textContent = `${connection.role_label} · Conexión #${connection.id}`;
    const url = document.createElement('code');
    url.textContent = connection.url;
    title.append(name, url);
    const badge = document.createElement('span');
    badge.className = `connection-badge ${connection.active ? 'active' : 'stopped'}`;
    badge.textContent = connection.active ? 'Activa' : 'Detenida';
    prependIcon(badge, connection.active ? 'confirmar' : 'pausa', 13);
    heading.append(title, badge);

    const details = document.createElement('p');
    details.className = 'connection-details';
    const listen = activeValue(connection, 'listen');
    const allowLan = activeValue(connection, 'allow_lan');
    const serverUrl = activeValue(connection, 'server_url');
    details.textContent = `Escucha: ${listen} · ${allowLan ? 'LAN habilitada' : 'solo local'}${serverUrl ? ` · Primario: ${serverUrl}` : ''}${hasPendingConfig(connection) ? ' · Cambios guardados; reinicia para aplicarlos' : ''}`;
    const actions = document.createElement('div');
    actions.className = 'button-row connection-actions';
    addAction(
      actions,
      'Cambiar de panel',
      'button primary compact',
      () => run(() => openConnection(connection.id, 'panel')),
      !connection.active,
      'inicio',
    );
    addAction(
      actions,
      'Configurar',
      'button secondary compact',
      () => run(async () => {
        await selectConnection(connection.id);
        setSection('connections');
        renderConfigForm(true);
        $('config-listen').focus();
      }),
      false,
      'ajustes',
    );
    if (connection.active) {
      addAction(
        actions,
        'Detener',
        'button danger compact',
        () => run(async () => {
          await invoke('desktop_stop_connection', { id: connection.id });
          await refreshConnections();
          setStatus(`Conexión #${connection.id} detenida. Sus registros se conservan.`, 'success');
        }),
      false,
      'pausa',
    );
    } else {
      addAction(
        actions,
        'Reiniciar',
        'button secondary compact',
        () => run(async () => {
          await invoke('desktop_restart_connection', { id: connection.id });
          await refreshConnections();
          setStatus(`Conexión #${connection.id} reiniciada.`, 'success');
        }),
      false,
      'sincronizar',
    );
    }
    card.append(heading, details, actions);
    list.append(card);
  }
}

function renderConfigForm(force = false) {
  const connection = selectedConnection();
  const id = connection?.id ?? null;
  if (!force && state.configDirty && state.configId === id) return;
  state.configId = id;
  state.configDirty = false;
  $('config-id').value = id == null ? '' : String(id);
  $('config-role').value = connection?.configured_role || connection?.role || 'primary';
  $('config-listen').value = connection?.listen || '127.0.0.1:0';
  $('config-server-url').value = connection?.server_url || '';
  $('config-allow-lan').checked = Boolean(connection?.allow_lan);
  for (const field of ['config-role', 'config-listen', 'config-server-url', 'config-allow-lan']) {
    $(field).disabled = !connection;
  }
  updateRoleFields('config');
}

function renderLogConnection() {
  const picker = $('log-connection');
  picker.replaceChildren();
  const general = document.createElement('option');
  general.value = 'global';
  general.textContent = 'Servidor general';
  picker.append(general);
  for (const connection of state.connections) {
    const option = document.createElement('option');
    option.value = String(connection.id);
    option.textContent = `#${connection.id} · ${connection.role_label}`;
    picker.append(option);
  }
  picker.disabled = false;
  const requested = state.logConnection == null
    ? state.selected == null ? 'global' : String(state.selected)
    : String(state.logConnection);
  picker.value = [...picker.options].some((option) => option.value === requested)
    ? requested
    : 'global';
}

function renderLogs() {
  const list = $('log-list');
  list.replaceChildren();
  const onlyErrors = $('errors-only').checked;
  const entries = state.logs.filter((entry) => !onlyErrors || entry.level === 'error');
  if (!entries.length) {
    const empty = document.createElement('p');
    empty.className = 'empty-state';
    empty.textContent = onlyErrors ? 'No hay errores registrados.' : 'Aún no hay registros para mostrar.';
    list.append(empty);
    return;
  }
  for (const entry of entries) {
    const row = document.createElement('div');
    row.className = `log-entry ${entry.level === 'error' ? 'error' : entry.level === 'warn' ? 'warning' : 'info'}`;
    const time = document.createElement('time');
    const date = new Date(Number(entry.timestamp) * 1000);
    time.textContent = Number.isNaN(date.getTime()) ? '—' : date.toLocaleTimeString('es-ES', { hour12: false });
    const level = document.createElement('span');
    level.className = 'log-level';
    level.textContent = entry.level === 'error' ? 'ERROR' : entry.level === 'warn' ? 'WARN' : 'INFO';
    prependIcon(level, entry.level === 'error' ? 'error' : entry.level === 'warn' ? 'advertencia' : 'informacion', 13);
    const message = document.createElement('span');
    message.className = 'log-message';
    message.textContent = entry.message;
    row.append(time, level, message);
    list.append(row);
  }
  list.scrollTop = list.scrollHeight;
}

function renderAll() {
  renderSummary();
  renderConnectionPicker();
  renderConnectionList();
  renderConfigForm();
  renderLogConnection();
}

function renderSnapshot(snapshot) {
  if (!snapshot || !Array.isArray(snapshot.connections)) {
    throw new Error('El servidor devolvió una lista de conexiones no válida.');
  }
  state.connections = snapshot.connections;
  const ids = new Set(state.connections.map((connection) => connection.id));
  state.selected = ids.has(snapshot.selected) ? snapshot.selected : null;
  if (state.selected == null && state.connections.length) {
    const fallback = state.connections.find((connection) => connection.active) || state.connections[0];
    state.selected = fallback.id;
  }
  renderAll();
}

async function refreshConnections() {
  const snapshot = await invoke('desktop_connections');
  renderSnapshot(snapshot);
  return snapshot;
}

async function selectConnection(id) {
  const snapshot = await invoke('desktop_select_connection', { id });
  renderSnapshot(snapshot);
}

async function openConnection(id, section) {
  const connection = state.connections.find((item) => item.id === id);
  if (!connection?.active) throw new Error('La conexión no está activa.');
  await invoke('desktop_open_connection', { id, section });
  state.selected = id;
  renderAll();
  const label = section === 'settings' ? 'Ajustes' : section === 'users' ? 'Usuarios' : 'Panel';
  setStatus(`${label} de la conexión #${id} abierto.`, 'success');
}

async function openSelected(section) {
  const connection = activeConnection();
  if (!connection) throw new Error('Inicia o selecciona una conexión activa.');
  await openConnection(connection.id, section);
}

async function run(action) {
  if (state.busy) return;
  state.busy = true;
  document.body.setAttribute('aria-busy', 'true');
  try {
    await action();
  } catch (error) {
    console.error('VXP Desktop:', error);
    setStatus(errorMessage(error), 'error');
  } finally {
    state.busy = false;
    document.body.removeAttribute('aria-busy');
  }
}

async function loadLogs() {
  if (state.logsLoading || !window.__TAURI__?.core?.invoke) return;
  state.logsLoading = true;
  try {
    const connection = $('log-connection').value;
    const result = connection === 'global' || !connection
      ? await invoke('desktop_server_logs', { limit: 200 })
      : await invoke('desktop_connection_logs', { id: Number(connection), limit: 200 });
    state.logs = Array.isArray(result.entries) ? result.entries : [];
    renderLogs();
  } catch (error) {
    setStatus(`No se pudieron leer los registros: ${errorMessage(error)}`, 'error');
  } finally {
    state.logsLoading = false;
  }
}

function stopLogPolling() {
  if (state.logsTimer != null) window.clearInterval(state.logsTimer);
  state.logsTimer = null;
}

function setSection(section) {
  state.section = section;
  for (const tab of document.querySelectorAll('[data-section]')) {
    const selected = tab.dataset.section === section;
    tab.classList.toggle('active', selected);
    tab.setAttribute('aria-selected', String(selected));
    tab.tabIndex = selected ? 0 : -1;
  }
  for (const name of ['server', 'connections', 'users', 'console']) {
    $(`section-${name}`).hidden = name !== section;
  }
  stopLogPolling();
  if (section === 'console') {
    void loadLogs();
    if (window.__TAURI__?.core?.invoke) {
      state.logsTimer = window.setInterval(() => void loadLogs(), 3000);
    }
  }
}

function bindEvents() {
  for (const tab of document.querySelectorAll('[data-section]')) {
    tab.addEventListener('click', () => setSection(tab.dataset.section));
  }
  $('start-role').addEventListener('change', () => updateRoleFields('start'));
  $('config-role').addEventListener('change', () => updateRoleFields('config'));
  $('config-form').addEventListener('input', () => { state.configDirty = true; });
  $('config-form').addEventListener('change', () => { state.configDirty = true; });

  $('start-form').addEventListener('submit', (event) => {
    event.preventDefault();
    run(async () => {
      const config = configFromForm('start');
      await invoke('desktop_start_connection', { config });
      await refreshConnections();
      setStatus('Servidor iniciado. El panel se abrió y la conexión ya está disponible para gestionar.', 'success');
      setSection('connections');
    });
  });
  $('config-form').addEventListener('submit', (event) => {
    event.preventDefault();
    run(async () => {
      const id = Number($('config-id').value);
      if (!Number.isInteger(id) || id <= 0) throw new Error('Selecciona una conexión para configurarla.');
      const config = configFromForm('config');
      await invoke('desktop_configure_connection', { id, config });
      state.configDirty = false;
      await refreshConnections();
      setStatus('Configuración guardada. Usa Reiniciar y aplicar para activar los cambios.', 'success');
    });
  });

  for (const id of ['refresh-server', 'refresh-connections']) {
    $(id).addEventListener('click', () => run(async () => {
      await refreshConnections();
      setStatus('Estado actualizado.', 'success');
    }));
  }
  $('connection-picker').addEventListener('change', () => run(async () => {
    const id = Number($('connection-picker').value);
    if (id > 0) {
      await selectConnection(id);
      setStatus(`Conexión #${id} seleccionada.`, 'success');
    }
  }));
  $('open-settings').addEventListener('click', () => run(() => openSelected('settings')));
  $('open-settings-selected').addEventListener('click', () => run(() => openSelected('settings')));
  $('open-users-short').addEventListener('click', () => run(() => openSelected('users')));
  $('open-users-management').addEventListener('click', () => run(() => openSelected('users')));
  $('open-panel').addEventListener('click', () => run(() => openSelected('panel')));
  $('restart-connection').addEventListener('click', () => run(async () => {
    const id = Number($('config-id').value);
    if (id <= 0) throw new Error('Selecciona una conexión para reiniciarla.');
    await invoke('desktop_restart_connection', { id });
    await refreshConnections();
    setStatus(`Conexión #${id} reiniciada con la configuración guardada.`, 'success');
  }));
  $('stop-connection').addEventListener('click', () => run(async () => {
    const id = Number($('config-id').value);
    if (id <= 0) throw new Error('Selecciona una conexión para detenerla.');
    await invoke('desktop_stop_connection', { id });
    await refreshConnections();
    setStatus(`Conexión #${id} detenida. Sus registros se conservan.`, 'success');
  }));
  $('refresh-logs').addEventListener('click', () => run(loadLogs));
  $('log-connection').addEventListener('change', () => {
    state.logConnection = $('log-connection').value;
    void loadLogs();
  });
  $('errors-only').addEventListener('change', renderLogs);
}

function init() {
  window.VXPIcons?.hydrateIcons();
  bindEvents();
  updateRoleFields('start');
  updateRoleFields('config');
  renderAll();
  setSection('server');
  if (!window.__TAURI__?.core?.invoke) {
    setStatus('La integración de escritorio no está disponible. Abre esta pantalla desde VXP Desktop.', 'error');
    return;
  }
  run(refreshConnections);
}

init();
