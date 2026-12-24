pragma Singleton
import QtQuick

// Como el de Quickshell: los nodos van en `nodes.values`. El test asigna lo que necesite.
QtObject {
    property var nodes: ({ values: [] })
    property var defaultAudioSink: null
    property var defaultAudioSource: null
    property var preferredDefaultAudioSink: null
    property var preferredDefaultAudioSource: null
    property bool ready: true
}
