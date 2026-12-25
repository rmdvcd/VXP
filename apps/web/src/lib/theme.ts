import { browser } from '$app/environment';
import { writable } from 'svelte/store';

export type Theme = 'light' | 'dark';
export const theme = writable<Theme>('dark');

export function initTheme(): void {
  if (!browser) return;
  const saved = localStorage.getItem('vxp.theme') as Theme | null;
  setTheme(saved === 'dark' || saved === 'light' ? saved : 'dark');
}

export function setTheme(value: Theme): void {
  theme.set(value);
  if (!browser) return;
  document.documentElement.dataset.theme = value;
  document.documentElement.style.colorScheme = value;
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', value === 'dark' ? '#121212' : '#f4f5f9');
  localStorage.setItem('vxp.theme', value);
}

export function toggleTheme(): void {
  setTheme(getTheme() === 'dark' ? 'light' : 'dark');
}

function getTheme(): Theme {
  if (!browser) return 'dark';
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
}
