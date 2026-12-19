const byId = (id) => document.getElementById(id);
let connected = false;

function message(text, isError = false) {
  byId('message').textContent = text || '';
  byId('message').style.color = isError ? '#8b2f2f' : '#17633a';
}

async function invoke(command, args = {}) {
  const tauri = window.__TAURI__;
  if (!tauri?.core?.invoke) throw new Error('La bridge nativa de Tauri no está disponible');
  return tauri.core.invoke(command, args);
}

function setConnected(value) {
  connected = value;
  byId('connection-state').textContent = value ? 'Conectado' : 'Sin conectar';
  byId('connection-state').classList.toggle('online', value);
  byId('logout').disabled = !value;
  byId('login-form').querySelector('button[type="submit"]').textContent = value ? 'Reconectar' : 'Conectar';
}

function emptyList(id, text) {
  const list = byId(id);
  list.replaceChildren();
  const item = document.createElement('li');
  item.textContent = text;
  list.append(item);
}

function renderUsers(users) {
  const list = byId('users');
  list.replaceChildren();
  if (!users.length) return emptyList('users', 'No hay usuarios.');
  for (const user of users) {
    const item = document.createElement('li');
    const details = document.createElement('div');
    const name = document.createElement('strong');
    name.textContent = user.username;
    const role = document.createElement('small');
    role.textContent = `${user.role} · ${user.id}`;
    details.append(name, role);
    item.append(details);
    list.append(item);
  }
}

function renderDevices(devices) {
  const list = byId('devices');
  list.replaceChildren();
  if (!devices.length) return emptyList('devices', 'No hay dispositivos emparejados.');
  for (const device of devices) {
    const item = document.createElement('li');
    const details = document.createElement('div');
    const name = document.createElement('strong');
    name.textContent = device.name;
    const role = document.createElement('small');
    role.textContent = `${device.role} · ${device.id}`;
    details.append(name, role);
    const revoke = document.createElement('button');
    revoke.type = 'button';
    revoke.className = 'danger';
    revoke.textContent = 'Revocar';
    revoke.addEventListener('click', async () => {
      if (!window.confirm(`¿Revocar la conexión de ${device.name}?`)) return;
      try {
        await invoke('admin_revoke_device', { id: device.id });
        message('Conexión revocada.');
        await refreshDevices();
      } catch (error) { message(String(error), true); }
    });
    item.append(details, revoke);
    list.append(item);
  }
}

async function refreshUsers() {
  if (!connected) return;
  try { renderUsers(await invoke('admin_list_users')); }
  catch (error) { message(String(error), true); }
}

async function refreshDevices() {
  if (!connected) return;
  try { renderDevices(await invoke('admin_list_devices')); }
  catch (error) { message(String(error), true); }
}

byId('login-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  message('Conectando…');
  try {
    const user = await invoke('admin_login', {
      gatewayUrl: byId('gateway-url').value,
      username: byId('username').value,
      password: byId('password').value
    });
    byId('password').value = '';
    setConnected(true);
    message(`Sesión de ${user.username} iniciada.`);
    await Promise.all([refreshUsers(), refreshDevices()]);
  } catch (error) {
    setConnected(false);
    message(String(error), true);
  }
});

byId('logout').addEventListener('click', async () => {
  try { await invoke('admin_logout'); } catch { /* la sesión local se limpia igualmente */ }
  setConnected(false);
  byId('users').replaceChildren();
  byId('devices').replaceChildren();
  byId('pairing').hidden = true;
  message('Sesión local cerrada.');
});

byId('user-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  try {
    await invoke('admin_create_user', {
      username: byId('new-username').value,
      password: byId('new-password').value,
      role: byId('new-role').value
    });
    byId('user-form').reset();
    message('Usuario creado.');
    await refreshUsers();
  } catch (error) { message(String(error), true); }
});

byId('create-pairing').addEventListener('click', async () => {
  if (!connected) return message('Conecta primero el panel.', true);
  try {
    const pairing = await invoke('admin_create_pairing');
    byId('qr').innerHTML = pairing.qr_svg;
    byId('native-url').value = pairing.native_url;
    byId('pairing-expiry').textContent = `El QR caduca en ${Math.max(0, Math.round((pairing.expires_at - Date.now() / 1000) / 60))} minutos. No compartas el token por canales públicos.`;
    byId('pairing').hidden = false;
    message('Invitación de un solo uso generada.');
  } catch (error) { message(String(error), true); }
});

byId('refresh-users').addEventListener('click', refreshUsers);
byId('refresh-devices').addEventListener('click', refreshDevices);
