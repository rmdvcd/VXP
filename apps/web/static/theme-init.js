(() => {
  const dark = window.matchMedia('(prefers-color-scheme: dark)').matches;
  const value = dark ? 'dark' : 'light';
  document.documentElement.dataset.theme = value;
  document.documentElement.style.colorScheme = value;
})();
