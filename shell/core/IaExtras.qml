pragma Singleton
import QtQuick
import Quickshell
import "iaf.js" as F

// Las funciones de la IA fuera del asistente: las acciones del portapapeles, el resumen de
// avisos, la paleta por descripción y los fondos creados. Lo privado (portapapeles y avisos) se
// pide con su tipo (`clip`, `avisos`) para que el núcleo lo deje en el motor local. El estado
// vive acá y no en los paneles: una respuesta que llega con el panel cerrado no se pierde.
Singleton {
    id: root

    readonly property var ia: Config.c.ia
    readonly property var fn: ia.funciones

    // La última acción del portapapeles: la entrada ({id, pinned}), la acción `k`, si espera,
    // el resultado (que ya quedó copiado), el motor que contestó y el error.
    property var clip: ({ id: "", pinned: false, k: "", busy: false, out: "", engine: "", error: "" })
    // El resumen de los avisos: de cuáles (`key`), si espera, el texto, el motor y el error.
    property var resumen: ({ key: "", busy: false, text: "", engine: "", error: "" })
    // La paleta por descripción: lo pedido, si espera, la última aplicada ([nombre, tono, croma]),
    // el motor, el error y si se puede deshacer.
    property var paleta: ({ q: "", busy: false, last: null, engine: "", error: "", undo: false })
    // Los fondos creados: el estado ('', 'generando', 'listo' o 'error'), lo pedido, las imágenes
    // y el error.
    property var crear: ({ state: "", q: "", paths: [], error: "" })

    // Los pedidos que esperan respuesta, y lo que había antes de la última paleta.
    property int _clipId: 0
    property int _resId: 0
    property int _palId: 0
    property int _imgId: 0
    property var _antes: null

    // El motor como lo muestra la etiqueta: 'local', 'nube' o 'none'.
    function chip(engine) {
        return engine === "local" || engine === "nube" ? engine : "none";
    }

    // Lo que se dice cuando no contestó ningún motor: el motivo del núcleo, si lo dio; si no, lo
    // privado necesita el local (`privado`, el texto para eso).
    function _sinMotor(privado, error) {
        if (error)
            return I18n.msg(error);
        if (privado)
            return privado === true ? I18n.t("Falta el motor local: instalá Ollama. Esto nunca va a la nube.") : privado;
        return I18n.t("No hay ningún motor disponible: falta Ollama y no hay una clave de API guardada.");
    }

    // ---------- portapapeles ----------

    // La acción `k` (ver F.CLIP) sobre la entrada `item` ({id, pinned, kind, text}).
    function clipAction(item, k) {
        if (!fn.clip || !F.clipable(item) || !F.CLIP_ORDEN[k])
            return;
        if (_clipId)
            Core.aiCancel(_clipId);
        _clipId = 0;
        // Primero el texto entero: la lista trae solo una vista de una línea.
        clip = { id: item.id, pinned: item.pinned, k: k, busy: true, out: "", engine: "", error: "" };
        Core.clipText(item.id, item.pinned);
    }

    function _clipTexto(ev) {
        if (!clip.busy || _clipId || ev.id !== clip.id || ev.pinned !== clip.pinned)
            return;
        if (ev.error || !String(ev.text || "").trim()) {
            clip = Object.assign({}, clip, { busy: false, error: I18n.msg(ev.error || "") || I18n.t("La IA no devolvió nada.") });
            return;
        }
        const r = F.clipAsk(clip.k, ev.text, I18n.lang);
        _clipId = Core.aiAsk("clip", r.messages, r.system, false);
    }

    function _clipFin(engine, text, error) {
        _clipId = 0;
        const out = F.clean(text);
        if (engine === "ninguno" || engine === "" || !out) {
            clip = Object.assign({}, clip, { busy: false, engine: chip(engine), error: engine === "ninguno" ? _sinMotor(ia.privClip === 1, error) : I18n.msg(error) || I18n.t("La IA no devolvió nada.") });
            return;
        }
        // El resultado queda copiado (si no se puede, `_sinCopiar` lo dice).
        clip = Object.assign({}, clip, { busy: false, out: out, engine: chip(engine), error: "" });
        copiar.enviar(F.COPY, out);
    }

    // ---------- resumen de avisos ----------

    // Resume los avisos si son 3 o más y cambiaron desde el último resumen (`force`: igual).
    function resumir(force) {
        const list = Notifs.list;
        if (!fn.avisos || !F.summarizable(list))
            return;
        const key = F.summaryKey(list);
        if (!force && key === resumen.key)
            return;
        if (_resId)
            Core.aiCancel(_resId);
        const r = F.summaryAsk(list, I18n.lang);
        resumen = { key: key, busy: true, text: "", engine: "", error: "" };
        _resId = Core.aiAsk("avisos", r.messages, r.system, false);
    }

    function _resFin(engine, text, error) {
        _resId = 0;
        const t = F.clean(text);
        if (engine === "ninguno" || engine === "" || !t) {
            const privado = ia.privAvisos === 1;
            resumen = Object.assign({}, resumen, { busy: false, engine: chip(engine), error: engine === "ninguno" ? _sinMotor(privado && I18n.t("Instalá Ollama para resumir los avisos sin mandarlos a la nube."), error) : I18n.msg(error) || I18n.t("La IA no devolvió nada.") });
            return;
        }
        resumen = Object.assign({}, resumen, { busy: false, text: t, engine: chip(engine), error: "" });
    }

    // ---------- paleta por descripción ----------

    function paletaPedir(q) {
        const s = String(q || "").trim();
        if (!fn.paleta || !s || paleta.busy)
            return;
        const r = F.paletteAsk(s, I18n.lang);
        paleta = Object.assign({}, paleta, { q: s, busy: true, error: "" });
        _palId = Core.aiAsk("paleta", r.messages, r.system, true);
    }

    function _palFin(engine, text, error) {
        _palId = 0;
        if (engine === "ninguno" || engine === "") {
            paleta = Object.assign({}, paleta, { busy: false, last: null, undo: false, engine: chip(engine), error: engine === "ninguno" ? _sinMotor(false, error) : I18n.msg(error) });
            return;
        }
        const p = F.parsePalette(text);
        if (!p) {
            paleta = Object.assign({}, paleta, { busy: false, last: null, undo: false, engine: chip(engine), error: error ? I18n.msg(error) : I18n.t("No entendí la paleta que armó la IA. Probá con otra descripción.") });
            return;
        }
        // Se aplica al instante; Deshacer vuelve a lo de antes de esta.
        _antes = F.paletteBefore(Config.c);
        Config.setAll(F.paletteChanges(p, Config.c));
        paleta = Object.assign({}, paleta, { busy: false, last: [p.name, p.h, p.c], engine: chip(engine), error: "", undo: true });
    }

    function paletaDeshacer() {
        if (!_antes)
            return;
        Config.setAll(_antes);
        _antes = null;
        paleta = Object.assign({}, paleta, { last: null, undo: false });
    }

    // ---------- fondos creados ----------

    // Cuatro fondos de `w` × `h` con la descripción `q`; se guardan solos en la carpeta de fondos.
    function crearFondos(q, w, h) {
        const s = String(q || "").trim();
        if (!fn.crear || !s || crear.state === "generando")
            return;
        crear = { state: "generando", q: s, paths: [], error: "" };
        _imgId = Core.aiImage(F.genPrompt(s), w, h, 4);
    }

    // Deja de esperar los fondos que se estaban creando.
    function crearCancelar() {
        if (crear.state !== "generando")
            return;
        Core.aiImageCancel(_imgId);
        _imgId = 0;
        crear = { state: "", q: crear.q, paths: [], error: "" };
    }

    Connections {
        target: Core

        function onAiDone(id, engine, text, error) {
            if (id === root._clipId)
                root._clipFin(engine, text, error);
            else if (id === root._resId)
                root._resFin(engine, text, error);
            else if (id === root._palId)
                root._palFin(engine, text, error);
        }

        function onClipTexted(ev) {
            root._clipTexto(ev);
        }

        function onAiImaged(ev) {
            if (ev.id !== root._imgId)
                return;
            if (ev.state === "listo") {
                root._imgId = 0;
                root.crear = Object.assign({}, root.crear, { state: "listo", paths: ev.paths || [], error: "" });
            } else if (ev.state === "error") {
                root._imgId = 0;
                root.crear = Object.assign({}, root.crear, { state: "error", paths: [], error: I18n.msg(ev.error || "") });
            }
        }
    }

    function _sinCopiar() {
        clip = Object.assign({}, clip, { error: I18n.t("No se pudo copiar con wl-copy.") });
    }

    // Copia el resultado de una acción del portapapeles.
    Entrada {
        id: copiar
        objectName: "ia-copiar"
        onFallo: root._sinCopiar()
        onExited: code => {
            if (code !== 0)
                root._sinCopiar();
        }
    }
}
