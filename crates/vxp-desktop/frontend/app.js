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
  status.textContent = 'Abriendo VXP…';
  const role = selectedRole();
  try {
    if (!window.__TAURI__?.core?.invoke) {
      throw new Error('La integración de escritorio no está disponible.');
    }
    const serverUrl = role === 'secondary' ? serverInput.value.trim() : null;
    await window.__TAURI__.core.invoke('desktop_start', {
      role,
      serverUrl,
    });
    // Rust abre la ventana principal y cierra esta pantalla de conexión.
    status.textContent = 'Panel abierto. Si se cerró, ábrelo desde el icono de VXP.';
  } catch (error) {
    console.error('No se pudo abrir VXP', error);
    status.textContent = role === 'secondary'
      ? 'No se pudo conectar con el otro equipo. Revisa la dirección e inténtalo de nuevo.'
      : 'No se pudo abrir VXP en este equipo. Inténtalo de nuevo.';
    button.disabled = false;
  }
});
