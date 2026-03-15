use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::GbaMachine;

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;

#[test]
fn initializes_bios_boot_register_banks_with_mgba_reset_stack_pointers() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xDEAD_BEEF)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_1234)
        })
        .unwrap();

    machine.initialize_bios_boot_state().unwrap();

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
            assert_eq!(register_file.program_status_register().try_privilege_mode()?, ArmPrivilegeMode::System);
            assert_eq!(register_file.read_register(0)?, 0);
            assert_eq!(register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?, 0x0000_0008);
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SYSTEM_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_IRQ_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SUPERVISOR_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SYSTEM_STACK_POINTER);
            Ok(())
        })
        .unwrap();
}

#[test]
fn initializes_bios_boot_state_for_the_first_bios_instruction_fetch() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.initialize_bios_boot_state().unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0000_0000);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );
}
