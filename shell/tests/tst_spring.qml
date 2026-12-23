import QtQuick
import QtTest
import "../core"

TestCase {
    id: caso
    name: "Spring"

    Spring {
        id: spring
    }

    Spring {
        id: inicial
        target: 30
    }

    function init() {
        Motion.still = false;
        spring.jump(0);
    }

    function cleanup() {
        Motion.still = false;
    }

    function test_reaches_target() {
        spring.target = 100;
        verify(spring.moving);
        tryVerify(() => spring.value > 0 && spring.value < 100, 1000);
        tryCompare(spring, "value", 100, 3000);
        compare(spring.velocity, 0);
        tryCompare(spring, "moving", false, 1000);
    }

    function test_still() {
        Motion.still = true;
        spring.target = 50;
        compare(spring.value, 50);
        verify(!spring.moving);
    }

    function test_initial_target_does_not_animate() {
        compare(inicial.value, 30);
        verify(!inicial.moving);
    }

    function test_jump() {
        spring.target = 100;
        tryVerify(() => spring.velocity > 0, 1000);
        spring.jump(20);
        compare(spring.value, 20);
        compare(spring.target, 20);
        compare(spring.velocity, 0);
        verify(!spring.moving);
        // Saltar y volver a apuntar arranca desde el punto del salto.
        spring.target = 100;
        verify(spring.moving);
        tryCompare(spring, "value", 100, 3000);
    }
}
