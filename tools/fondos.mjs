// Genera los fondos incluidos a partir del prototipo (docs/prototipo/smooty.html).
// Uso: node tools/fondos.mjs
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright');

const raiz = new URL('../', import.meta.url);
const html = await readFile(new URL('docs/prototipo/smooty.html', raiz), 'utf8');
const desde = html.indexOf('const WL=');
const hasta = html.indexOf('let own=null', desde);
if (desde < 0 || hasta < 0) throw new Error('No encontré los fondos en el prototipo');

// En el mismo orden que WL.
const nombres = ['cordillera', 'salar', 'quebrada', 'noche'];
const destino = new URL('shell/assets/fondos/', raiz);
await mkdir(destino, { recursive: true });

const navegador = await chromium.launch();
try {
  const pagina = await navegador.newPage();
  await pagina.addScriptTag({ content: html.slice(desde, hasta) });
  for (const [i, nombre] of nombres.entries()) {
    const url = await pagina.evaluate(
      (i) => paint(i, 3840, 2160).toDataURL('image/jpeg', 0.92),
      i,
    );
    const archivo = new URL(`${nombre}.jpg`, destino);
    await writeFile(archivo, Buffer.from(url.split(',')[1], 'base64'));
    console.log(`${nombre}.jpg`);
  }
} finally {
  await navegador.close();
}
