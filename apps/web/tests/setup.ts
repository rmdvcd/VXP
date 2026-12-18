import '@testing-library/jest-dom/vitest';

// Node 26 expone un localStorage global experimental que es undefined sin
// --localstorage-file y tapa el de jsdom. Restaura el de la ventana o uno en memoria.
if (typeof globalThis.localStorage === 'undefined' || !globalThis.localStorage) {
  const data = new Map<string, string>();
  const fallback: Storage = {
    get length() {
      return data.size;
    },
    clear: () => data.clear(),
    getItem: (key) => (data.has(key) ? data.get(key)! : null),
    key: (index) => Array.from(data.keys())[index] ?? null,
    removeItem: (key) => {
      data.delete(key);
    },
    setItem: (key, value) => {
      data.set(key, String(value));
    }
  };
  const storage =
    typeof window !== 'undefined' && window.localStorage ? window.localStorage : fallback;
  Object.defineProperty(globalThis, 'localStorage', {
    value: storage,
    configurable: true
  });
}
