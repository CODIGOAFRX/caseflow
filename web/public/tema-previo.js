// Se carga antes de pintar nada, para que quien prefiera el modo claro no vea un destello negro.
try {
  if (localStorage.getItem('caseflow-tema') === 'claro') {
    document.documentElement.dataset.tema = 'claro';
    document.querySelector('meta[name="color-scheme"]').content = 'light';
  }
} catch { /* sin almacenamiento, el oscuro de siempre */ }
