import assert from 'node:assert/strict';
import test from 'node:test';

import {
  assertCapabilityDelegation,
  assertOverrideDelegation,
  authorizationFor,
  effectiveCapabilities,
  effectivePermissions,
  hasCapability,
  normalizeOverrideForStorage
} from './demo-authorization.mjs';

const user = (role, permissionOverrides = null) => ({ role, permissionOverrides });

test('administration no concede capacidades técnicas a no-Admin', () => {
  const legacy = user('jefe', ['administration']);
  assert.deepEqual(effectiveCapabilities(legacy), [
    'panel_read', 'users_manage', 'settings_manage', 'audit_read', 'backup_create',
    'backup_restore', 'license_manage'
  ]);
  assert.equal(effectivePermissions(legacy).includes('administration'), false);
  assert.equal(hasCapability(legacy, 'license_delete'), false);
  assert.equal(hasCapability(user('jefe', ['license_delete']), 'license_delete'), false);
  assert.equal(hasCapability(user('admin', ['license_delete']), 'license_delete'), true);
});

test('los overrides legacy conservan su proyección explícita', () => {
  assert.deepEqual(effectivePermissions(user('manager', ['management'])), ['management']);
  assert.deepEqual(effectivePermissions(user('operator', ['sales'])), ['sales']);
  assert.deepEqual(effectivePermissions(user('reader', ['monitoring'])), ['monitoring']);
});

test('un override vacío no hereda el rol', () => {
  const legacy = user('vendedor', []);
  assert.deepEqual(effectiveCapabilities(legacy), []);
  assert.deepEqual(effectivePermissions(legacy), []);
  assert.equal(authorizationFor(legacy).permissions_overridden, true);
});

test('el umbrella se normaliza sin valores reservados latentes', () => {
  assert.deepEqual(normalizeOverrideForStorage(['administration']), [
    'audit_read', 'backup_create', 'backup_restore', 'license_manage', 'panel_read',
    'settings_manage', 'users_manage'
  ]);
  assert.deepEqual(normalizeOverrideForStorage(['license_delete', 'sales_write']), ['sales_write']);
  assert.throws(
    () => assertOverrideDelegation('jefe', ['license_delete']),
    (error) => error.status === 403
  );
  assert.doesNotThrow(() => assertOverrideDelegation('jefe', ['administration']));
});

test('un actor no-Admin no puede delegar capacidades que no posee', () => {
  const restricted = user('supervisor', ['users_manage']);
  assert.doesNotThrow(() => assertCapabilityDelegation(restricted, ['users_manage']));
  assert.throws(
    () => assertCapabilityDelegation(restricted, ['sales_write']),
    (error) => error.status === 403
  );
  assert.throws(
    () => assertCapabilityDelegation(restricted, ['license_delete']),
    (error) => error.status === 403
  );
  assert.doesNotThrow(() => assertCapabilityDelegation(user('admin', []), ['license_delete']));
});

test('la proyección Admin conserva el umbrella y la concesión granular', () => {
  assert.deepEqual(authorizationFor(user('admin', ['administration'])).permissions, ['administration']);
  assert.equal(hasCapability(user('admin', ['administration']), 'license_delete'), true);
  assert.equal(hasCapability(user('admin', ['license_delete']), 'license_delete'), true);
});
