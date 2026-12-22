package org.gaiatv.gaia;

/**
 * Test JVM unitaire sans dependance externe pour GamepadManager.SlotRegistry (Lot 16.3).
 * Execute via javac + java -ea.
 */
public final class GamepadSlotRegistryJvmTest {
    public static void main(String[] args) {
        GamepadManager.SlotRegistry reg = new GamepadManager.SlotRegistry();

        assert reg.assignOrGetSlot(101, "DualSense") == 0;
        assert reg.assignOrGetSlot(202, "Xbox") == 1;
        assert reg.assignOrGetSlot(303, "8BitDo") == 2;
        assert reg.assignOrGetSlot(404, "Switch Pro") == 3;
        assert reg.activeCount() == 4;
        assert "Xbox".equals(reg.profileForSlot(1));
        assert "Switch Pro".equals(reg.profileForSlot(3));

        // P1 maintains stick -> first emits, second within 130ms blocked, P2 emits immediately
        assert reg.shouldEmitStickNav(101, "DualSense", 1000L, true, 130L);
        assert !reg.shouldEmitStickNav(101, "DualSense", 1050L, true, 130L);
        assert reg.shouldEmitStickNav(202, "Xbox", 1050L, true, 130L);
        // P1 emits again after debounce
        assert reg.shouldEmitStickNav(101, "DualSense", 1140L, true, 130L);
        // Release resets debounce for P1
        assert !reg.shouldEmitStickNav(101, "DualSense", 1150L, false, 130L);
        assert reg.shouldEmitStickNav(101, "DualSense", 1160L, true, 130L);

        // Detaching slot 1 lets a 5th controller reuse slot 1
        assert reg.detach(202);
        assert reg.activeCount() == 3;
        assert reg.assignOrGetSlot(505, "Gamepad") == 1;
        assert "Gamepad".equals(reg.profileForSlot(1));
        assert reg.activeCount() == 4;

        String json = reg.summaryJson();
        assert json.contains("\"max_players\":4");
        assert json.contains("\"active\":4");
        assert json.contains("\"device_id\":505");
        assert json.contains("\"profile\":\"DualSense\"");

        System.out.println("GAMEPAD_SLOT_REGISTRY_JVM_TEST_OK active=" + reg.activeCount());
    }
}
