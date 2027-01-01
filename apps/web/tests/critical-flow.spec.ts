import { expect, test } from '@playwright/test';

test('critical product and sale flow', async ({ page }) => {
  const ownerUsername = 'jefe-e2e';
  const ownerPin = '123456';
  await page.goto('/acceso');
  const ownerSetupButton = page.getByRole('button', { name: 'Crear Jefe y entrar' });
  const loginButton = page.getByRole('button', { name: 'Entrar', exact: true });
  await expect(ownerSetupButton.or(loginButton)).toBeVisible();
  if (await ownerSetupButton.isVisible()) {
    await page.getByLabel('Usuario Admin', { exact: true }).fill('admin');
    await page.getByLabel('PIN o contraseña Admin actual', { exact: true }).fill('910409');
    await page.getByLabel('Usuario Jefe', { exact: true }).fill(ownerUsername);
    await page.getByLabel('Tu PIN de Jefe', { exact: true }).fill(ownerPin);
    await page.getByLabel('Confirmar PIN', { exact: true }).fill(ownerPin);
    await ownerSetupButton.click();
  } else {
    // El alta del dueño ya existe: la prueba comercial debe autenticarse como
    // Jefe, no como la cuenta técnica Admin del desarrollador.
    await page.getByLabel('Usuario', { exact: true }).fill(ownerUsername);
    await page.getByLabel('PIN o contraseña', { exact: true }).fill(ownerPin);
    await loginButton.click();
  }
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole('heading', { name: 'Panel', exact: true })).toBeVisible();

  await page.getByRole('link', { name: 'Productos', exact: true }).click();
  await page.getByRole('button', { name: 'Nuevo producto' }).click();
  const suffix = Math.random().toString(36).slice(2, 8);
  const productName = `ProdTest_${suffix}`;
  await page.getByLabel('Nombre', { exact: true }).fill(productName);
  await page.getByLabel('SKU', { exact: true }).fill(`SKU_${suffix}`);
  await page.getByLabel('Precio (centavos)').fill('1000');
  await page.getByLabel('Existencias iniciales').fill('10');
  await page.getByLabel('Alerta de stock').fill('2');
  await page.getByRole('button', { name: 'Crear producto', exact: true }).click();
  await expect(page.getByText(productName, { exact: true })).toBeVisible();

  await page.getByRole('link', { name: 'Ventas', exact: true }).click();
  const productSelect = page.getByLabel('Producto', { exact: true }).first();
  const option = productSelect.locator('option', { hasText: productName }).first();
  const value = await option.getAttribute('value');
  await productSelect.selectOption(value!);
  await page.getByLabel('Cantidad', { exact: true }).first().fill('2');
  await page.getByRole('button', { name: /Confirmar venta/ }).click();
  await expect(page.getByText('Venta registrada y existencias actualizadas.')).toBeVisible();

  await page.getByRole('link', { name: 'Reportes', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Reportes', exact: true })).toBeVisible();

  for (const [label, filename] of [
    ['Productos CSV', 'vxp-productos.csv'],
    ['Productos JSON', 'vxp-productos.json'],
    ['Ventas CSV', 'vxp-ventas.csv'],
    ['Ventas JSON', 'vxp-ventas.json']
  ]) {
    const downloadPromise = page.waitForEvent('download');
    await page.getByRole('button', { name: label, exact: true }).click();
    const download = await downloadPromise;
    expect(download.suggestedFilename()).toBe(filename);
  }

  await page.getByRole('link', { name: 'Operaciones', exact: true }).click();
  await expect(page).toHaveURL(/\/operaciones$/);
  const moduleTitle = page.locator('.records-card h2');
  await expect(moduleTitle).toHaveText('Cuadre');
  await page.getByRole('button', { name: 'Tasas', exact: true }).click();
  await expect(page).toHaveURL(/\/operaciones\?modulo=monedas$/);
  await expect(moduleTitle).toHaveText('Tasas');
  await page.goBack();
  await expect(page).toHaveURL(/\/operaciones$/);
  await expect(moduleTitle).toHaveText('Cuadre');
  await page.goForward();
  await expect(page).toHaveURL(/\/operaciones\?modulo=monedas$/);
  await expect(moduleTitle).toHaveText('Tasas');

  await page.emulateMedia({ reducedMotion: 'reduce' });
  const durations = await page.locator('.page-content').evaluate((element) => {
    const style = window.getComputedStyle(element);
    return [style.animationDuration, style.transitionDuration].flatMap((value) =>
      value.split(',').map((duration) => {
        const normalized = duration.trim();
        const amount = Number.parseFloat(normalized);
        return normalized.endsWith('ms') ? amount : amount * 1000;
      })
    );
  });
  expect(durations.length).toBeGreaterThan(0);
  expect(durations.every((duration) => duration <= 0.02)).toBe(true);
});
