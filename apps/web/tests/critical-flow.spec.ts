import { expect, test } from '@playwright/test';

test('critical product and sale flow', async ({ page }) => {
  await page.goto('/acceso');
  const setupButton = page.getByRole('button', { name: 'Crear administrador' });
  const loginButton = page.getByRole('button', { name: 'Entrar', exact: true });
  await expect(setupButton.or(loginButton)).toBeVisible();
  if (await setupButton.isVisible()) {
    await page.getByLabel('Usuario').fill('admin');
    await page.getByLabel('Contraseña').fill('clave-segura-123');
    await setupButton.click();
  } else {
    await page.getByLabel('Usuario').fill('admin');
    await page.getByLabel('Contraseña').fill('clave-segura-123');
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
});
