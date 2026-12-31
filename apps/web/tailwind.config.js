import daisyui from 'daisyui';

/** @type {import('tailwindcss').Config} */
export default {
  content: ['./src/**/*.{html,js,svelte,ts}'],
  darkMode: ['class', '[data-theme="dark"]'],
  theme: {
    extend: {
      colors: {
        brand: {
          50: 'var(--primary-soft)',
          100: 'var(--primary-soft)',
          500: 'var(--primary)',
          600: 'var(--primary-strong)',
          700: 'var(--primary-strong)',
          900: 'var(--text)'
        }
      },
      fontFamily: {
        sans: ['system-ui', '-apple-system', 'BlinkMacSystemFont', 'Segoe UI', 'sans-serif']
      }
    }
  },
  plugins: [daisyui]
};
