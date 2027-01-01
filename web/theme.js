'use strict';
// Loaded in <head> so a saved choice applies before the first paint. No choice = follow the system.
(() => {
  const saved = localStorage.getItem('dbsc-theme');
  if (saved === 'light' || saved === 'dark') document.documentElement.dataset.theme = saved;
})();
