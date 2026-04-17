use emulation_arm_core::ArmPrivilegeMode;

use crate::GbaMachine;

pub(super) fn step_until_irq_is_serviced(machine: &mut GbaMachine) {
    for _step_index in 0..16 {
        machine.step(1).unwrap();
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
        {
            return;
        }
    }

    panic!("expected the machine to service the pending IRQ within the bounded step budget");
}
