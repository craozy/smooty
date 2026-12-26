import QtQuick
import Quickshell
import "../../core"
import ".."
import "../../core/config.js" as C
import "../../core/core.js" as K
import "../../widgets" as W

// Ajustes → Energía y bloqueo: la inactividad, el rendimiento y el modo juego, bloquear ahora y la
// pantalla de inicio.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property Item overlay: win && win.overlay ? win.overlay : null
    // Sin Icon.qml (Qt < 6.7) las filas van sin ícono.
    readonly property bool iconos: !!win && !!win.iconos
    // La pantalla de inicio de Smooty está instalada (lo dice el núcleo).
    readonly property bool instalada: !!Core.greeter && Core.greeter.installed
    readonly property bool sinClave: !!Core.greeter && Core.greeter.auto_user !== ""
    // La sesión sin elegir es la del compositor que corre.
    readonly property string sesion: c.ses || K.sessionName(Core.compositor)
    // Las sesiones instaladas de los 4 compositores.
    readonly property var sesiones: {
        const propias = Object.keys(K.SESSIONS).concat(Object.keys(K.SESSIONS).map(k => K.SESSIONS[k].toLowerCase()));
        const lista = (Core.greeter ? Core.greeter.sessions : []).filter(s => propias.indexOf(s.toLowerCase()) >= 0);
        if (sesion && lista.indexOf(sesion) < 0)
            lista.push(sesion);
        return lista.map(s => [s, s]);
    }
    // "Entrar sin contraseña": lo que se pide mientras la tarjeta espera la contraseña.
    property bool _pidiendo: false
    property bool _prender: false
    // El último "Aplicar" no salió: el núcleo no estaba corriendo.
    property bool _sinNucleo: false

    // La contraseña va del campo al núcleo y el campo queda vacío: no se guarda. Si el núcleo
    // no está, la tarjeta queda abierta con un aviso para volver a probar.
    function _aplicar() {
        const salio = Core.greeterAuto(_prender, Quickshell.env("USER") || Config.home.replace(/.*\//, ""), sesion, campo.text);
        campo.text = "";
        _sinNucleo = !salio;
        if (salio)
            _pidiendo = false;
    }

    function _cerrarTarjeta() {
        campo.text = "";
        _pidiendo = false;
        _sinNucleo = false;
    }

    // Tocarlo con la tarjeta abierta la cierra sin cambiar nada.
    function _tocarSinClave() {
        if (_pidiendo) {
            _cerrarTarjeta();
            return;
        }
        _prender = !sinClave;
        _pidiendo = true;
        campo.forceActiveFocus();
    }

    // Sin la pantalla de inicio la tarjeta se esconde: lo escrito no se queda en el campo.
    onInstaladaChanged: if (!instalada) _cerrarTarjeta()

    // Si no se pudo escuchar a logind o tomar el inhibidor: se suspende sin esperar al bloqueo.
    Fallo {
        fuente: "logind"
    }

    W.Group {
        title: I18n.t("Sin actividad")

        W.SetRow {
            label: I18n.t("Bloquear")

            W.Select {
                objectName: "lk"
                options: I18n.opts(C.MIN)
                current: seccion.c.lk
                overlay: seccion.overlay
                onPicked: v => Config.set("lk", v)
            }
        }

        W.SetRow {
            label: I18n.t("Apagar la pantalla")

            W.Select {
                objectName: "so"
                options: I18n.opts(C.MIN)
                current: seccion.c.so
                overlay: seccion.overlay
                onPicked: v => Config.set("so", v)
            }
        }

        W.SetRow {
            label: I18n.t("Suspender")

            W.Select {
                objectName: "su"
                options: I18n.opts(C.MIN)
                current: seccion.c.su
                overlay: seccion.overlay
                onPicked: v => Config.set("su", v)
            }
        }

        W.SetRow {
            label: I18n.t("Sin suspender")
            desc: I18n.t("Frena todo lo anterior hasta reiniciar")

            W.Switch {
                objectName: "awake"
                checked: Ctl.awake
                onToggled: Ctl.awake = !Ctl.awake
            }
        }
    }

    // El perfil de energía y el modo juego (después de lo de inactividad, como el prototipo).
    JuegoGrupo {
        iconos: seccion.iconos
    }

    W.Group {
        title: I18n.t("Ahora")

        W.SetRow {
            label: I18n.t("Bloquear la sesión")
            icon: seccion.iconos ? "lock" : ""

            W.Btn {
                objectName: "bloquearAhora"
                kind: "p"
                text: I18n.t("Bloquear")
                onClicked: Ctl.lock()
            }
        }
    }

    // Si falló algo de la pantalla de inicio en el núcleo.
    Fallo {
        fuente: "greeter"
    }

    W.Group {
        title: I18n.t("Inicio de sesión")

        W.SetRow {
            objectName: "inicio"
            enabled: seccion.instalada
            label: I18n.t("Pantalla de inicio")
            desc: seccion.instalada ? I18n.t("Smooty sobre greetd, con el mismo estilo que el bloqueo") : I18n.t("La pantalla de inicio de Smooty no está instalada: corré install.sh.")
            icon: seccion.iconos ? "login" : ""

            W.Btn {
                objectName: "vistaPrevia"
                opacity: enabled ? 1 : .45
                kind: "p"
                text: I18n.t("Vista previa")
                onClicked: Quickshell.execDetached(["env", "SMOOTY_GREETER_PREVIEW=1", "qs", "-p", "/usr/local/share/smooty/shell/greeter.qml"])
            }
        }

        W.SetRow {
            objectName: "sesion"
            enabled: seccion.instalada
            label: I18n.t("Sesión predeterminada")
            desc: I18n.t("Si no elegís otra al entrar")

            W.Select {
                objectName: "ses"
                opacity: enabled ? 1 : .45
                options: seccion.sesiones
                current: seccion.sesion
                overlay: seccion.overlay
                onPicked: v => Config.set("ses", v)
            }
        }

        W.SetRow {
            objectName: "mismo"
            enabled: seccion.instalada
            label: I18n.t("Mismo fondo y colores que la shell")
            desc: I18n.t("Se copian cada vez que cambiás el fondo")

            W.Switch {
                objectName: "dmw"
                checked: seccion.c.dmw === 1
                onToggled: Config.set("dmw", seccion.c.dmw === 1 ? 0 : 1)
            }
        }

        W.SetRow {
            objectName: "recordar"
            enabled: seccion.instalada
            label: I18n.t("Recordar el último usuario")

            W.Switch {
                objectName: "dmu"
                checked: seccion.c.dmu === 1
                onToggled: Config.set("dmu", seccion.c.dmu === 1 ? 0 : 1)
            }
        }

        W.SetRow {
            objectName: "auto"
            enabled: seccion.instalada
            label: I18n.t("Entrar sin contraseña")
            // El aviso del núcleo (una contraseña mala, por ejemplo), si hay.
            desc: Core.greeter && Core.greeter.msg ? I18n.msg(Core.greeter.msg) : I18n.t("Solo si nadie más usa el equipo")

            W.Switch {
                objectName: "autoSwitch"
                checked: seccion._pidiendo ? seccion._prender : seccion.sinClave
                onToggled: seccion._tocarSinClave()
            }
        }

        W.SetRow {
            objectName: "tarjeta"
            visible: seccion._pidiendo && seccion.instalada
            full: true

            W.Label {
                width: parent.width
                text: I18n.t("Para cambiar esto, Smooty edita /etc/greetd/config.toml y pide tu contraseña.")
                wrapMode: Text.Wrap
            }

            W.TextBox {
                id: campo
                objectName: "contrasena"
                password: true
                placeholder: I18n.t("Contraseña")
            }

            W.Label {
                objectName: "sinNucleo"
                visible: seccion._sinNucleo
                width: parent.width
                text: I18n.t("Smooty no está corriendo: probá de nuevo en un momento.")
                color: Theme.err
                wrapMode: Text.Wrap
            }

            W.Btn {
                objectName: "aplicar"
                kind: "p"
                text: I18n.t("Aplicar")
                onClicked: seccion._aplicar()
            }
        }
    }
}
