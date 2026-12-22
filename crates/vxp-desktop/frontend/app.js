const form = document.querySelector('#role-form');
const serverField = document.querySelector('#server-field');
const serverInput = document.querySelector('#server-url');
const button = document.querySelector('#start-button');
const status = document.querySelector('#status');

function selectedRole() {
  return form.elements.role.value;
}

function updateRole() {
  const secondary = selectedRole() === 'secondary';
  serverField.hidden = !secondary;
  serverInput.required = secondary;
}

form.addEventListener('change', updateRole);
updateRole();

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  button.disabled = true;
  status.textContent = 'Iniciando…';
  try {
    if (!window.__TAURI__?.core?.invoke) {
      throw new Error('No se pudo inicializar la integración de escritorio.');
    }
    const role = selectedRole();
    const serverUrl = role === 'secondary' ? serverInput.value.trim() : null;
    const url = await window.__TAURI__.core.invoke('desktop_start', {
      role,
      serverUrl,
    });
    window.location.assign(url);
  } catch (error) {
    status.textContent = error instanceof Error ? error.message : String(error);
    button.disabled = false;
  }
});
