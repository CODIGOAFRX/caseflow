// Hace de navegador en las pruebas: abre la dirección y sigue las redirecciones, como si la persona
// consintiera al momento. Se usa con el doble de OpenAI: CASEFLOW_NAVEGADOR=pruebas/navegador-falso.mjs
import { pausa } from './cerebro.mjs';

await pausa();
await fetch(process.argv[2]).catch((e) => process.stderr.write(`${e.message}\n`));
