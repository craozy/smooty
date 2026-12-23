import QtQuick
import Quickshell.Services.Notifications
import "../core"

// Recibe las notificaciones del escritorio y las pasa a Notifs. Una sola por shell.
NotificationServer {
    keepOnReload: false
    bodySupported: true
    imageSupported: true
    actionsSupported: true
    inlineReplySupported: true

    onNotification: n => {
        n.tracked = true;
        const key = Notifs.push({
            id: n.id,
            appName: n.appName,
            appIcon: n.appIcon,
            image: n.image,
            summary: n.summary,
            body: n.body,
            urgent: n.urgency === NotificationUrgency.Critical,
            hasInlineReply: n.hasInlineReply,
            transient: n.transient
        }, n);
        // Una app que reemplaza su aviso cambia el mismo objeto.
        const cambiar = () => Notifs.update(key, { title: n.summary, body: n.body });
        n.summaryChanged.connect(cambiar);
        n.bodyChanged.connect(cambiar);
        n.closed.connect(reason => {
            // Los descartados ya los sacó Notifs.
            if (reason !== NotificationCloseReason.Dismissed)
                Notifs.forget(key);
        });
    }
}
