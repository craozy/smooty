// ==UserScript==
// @name           smooty_recarga
// @description    Cambia los colores de Smooty en Zen sin reiniciar el navegador.
// ==/UserScript==

// Smooty escribe sus colores en userChrome.css (la ventana) y userContent.css (los
// sitios) de su carpeta de temas. El perfil los importa, pero Zen los lee una sola vez,
// al arrancar. Este módulo corre una vez por sesión (fx-autoconfig carga los .sys.mjs de
// chrome/JS fuera de las ventanas, así sigue aunque se cierre la primera): cada 1 s mira
// la fecha de cambio de cada archivo y, si cambió, registra el contenido nuevo como hoja
// de agente y saca la anterior. Las reglas de las plantillas llevan !important: una hoja
// de agente con !important le gana a la copia vieja que importó el perfil al arrancar.
//
// Escrito para Smooty (MIT). Smooty reemplaza la carpeta de abajo al copiarlo al perfil.

import { setInterval } from "resource://gre/modules/Timer.sys.mjs";

const CARPETA = "@SMOOTY_TEMAS_ZEN@";
const CADA_MS = 1000;

const sss = Cc["@mozilla.org/content/style-sheet-service;1"].getService(
  Ci.nsIStyleSheetService
);

const HOJAS = [
  // Como hoja de agente también llegaría a los sitios: se la limita a la ventana.
  {
    archivo: "userChrome.css",
    envolver: (css) => `@-moz-document url-prefix("chrome:") {\n${css}\n}\n`,
  },
  // Las reglas de cada sitio ya van en su propio @-moz-document.
  { archivo: "userContent.css", envolver: (css) => css },
].map((h) => ({ ...h, ruta: PathUtils.join(CARPETA, h.archivo), uri: null, visto: "" }));

function sacar(h) {
  if (h.uri && sss.sheetRegistered(h.uri, sss.AGENT_SHEET)) {
    sss.unregisterSheet(h.uri, sss.AGENT_SHEET);
  }
  h.uri = null;
}

function poner(h, css) {
  // Por data: el navegador no puede devolver una copia guardada del archivo viejo.
  const uri = Services.io.newURI(
    "data:text/css;charset=utf-8," + encodeURIComponent(h.envolver(css))
  );
  sss.loadAndRegisterSheet(uri, sss.AGENT_SHEET);
  // La nueva entra antes de que salga la vieja: no parpadea.
  sacar(h);
  h.uri = uri;
}

async function mirar(h) {
  let info;
  try {
    info = await IOUtils.stat(h.ruta);
  } catch {
    // Sin el archivo (Zen apagado en Smooty): quedan los colores del arranque.
    sacar(h);
    h.visto = "";
    return;
  }
  const marca = `${info.lastModified}:${info.size}`;
  if (marca === h.visto) {
    return;
  }
  // Smooty escribe con un temporal y lo renombra: nunca se lee un archivo a medias.
  const css = await IOUtils.readUTF8(h.ruta);
  poner(h, css);
  h.visto = marca;
}

let ocupado = false;

async function vuelta() {
  if (ocupado) {
    return;
  }
  ocupado = true;
  try {
    for (const h of HOJAS) {
      try {
        await mirar(h);
      } catch (e) {
        console.error(`smooty_recarga: ${h.archivo}`, e);
      }
    }
  } finally {
    ocupado = false;
  }
}

vuelta();
setInterval(vuelta, CADA_MS);
