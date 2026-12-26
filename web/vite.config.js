import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

const ruta = (r) => fileURLToPath(new URL(r, import.meta.url));

// La misma web sale dos veces: la que sirve CaseFlow y la de pedrogomez.dev, que se conecta al CaseFlow de cada uno.
export default defineConfig(({ mode }) => {
  const publica = mode === 'publica';
  return {
    base: publica ? '/proyecto/caseflow/' : '/',
    publicDir: 'public',
    server: { proxy: { '/api': { target: 'http://127.0.0.1:4310', configure: (p) => p.on('proxyReq', (r) => { r.setHeader('Host', '127.0.0.1:4310'); r.removeHeader('Origin'); }) } } },
    build: {
      outDir: publica ? 'dist-publica' : 'dist', emptyOutDir: true, target: 'es2024', assetsInlineLimit: 0, modulePreload: { polyfill: false },
      rollupOptions: { input: { oficina: ruta('index.html'), sistema: ruta('sistema/index.html'), como: ruta('como-funciona/index.html'), chat: ruta('chat/index.html') } },
    },
  };
});
