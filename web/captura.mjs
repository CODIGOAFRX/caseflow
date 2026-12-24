// node captura.mjs salida.png "ruta?query" ancho alto [salida ruta ancho alto ...]
import { createRequire } from 'node:module'; import os from 'node:os';
const { chromium } = createRequire(import.meta.url)(os.homedir() + '/AppData/Roaming/npm/node_modules/@playwright/cli/node_modules/playwright-core');
const nav = await chromium.launch({ channel: 'chrome', args: ['--use-angle=d3d11', '--enable-gpu', '--ignore-gpu-blocklist'] });
const a = process.argv.slice(2), tareas = []; for (let i = 0; i < a.length; i += 4) tareas.push(a.slice(i, i + 4));
await Promise.all(tareas.map(async ([sal, ruta, w, h]) => { const p = await nav.newPage({ viewport: { width: +w, height: +h }, deviceScaleFactor: +w < 500 ? 2 : 1 });
  p.on('console', (m) => ['error', 'log'].includes(m.type()) && console.log(sal.split('/').pop(), m.text())); p.on('pageerror', (e) => console.log('ERROR', e.message));
  await p.goto('http://127.0.0.1:4311/' + ruta); await p.waitForFunction(() => document.title === 'listo', null, { timeout: 25000 }).catch(() => console.log('sin terminar', sal)); await p.screenshot({ path: sal }); }));
await nav.close();
