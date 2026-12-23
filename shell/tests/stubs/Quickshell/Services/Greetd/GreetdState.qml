pragma Singleton
import QtQuick

// Como `GreetdState` de Quickshell.
QtObject {
    enum Enum { Inactive, Authenticating, ReadyToLaunch, Launching, Launched }
}
