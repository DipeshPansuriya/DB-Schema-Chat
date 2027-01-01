'use strict';
// Loaded in <head> so a saved choice applies before the first paint. No choice = follow the system, in the Calm style.
(() => {
  const saved = localStorage.getItem('dbsc-theme');
  if (saved === 'light' || saved === 'dark') document.documentElement.dataset.theme = saved;
  if (localStorage.getItem('dbsc-style') === 'friendly') document.documentElement.dataset.style = 'friendly';
})();
