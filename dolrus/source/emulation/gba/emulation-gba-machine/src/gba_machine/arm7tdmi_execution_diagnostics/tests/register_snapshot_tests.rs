use super::*;

#[test]
fn register_snapshot_reports_the_saved_program_status_register_shadow_in_system_mode() {
    let mut register_file = ArmRegisterFile::default();
    register_file
        .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        .unwrap();

    let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

    assert!(formatted_register_snapshot.contains("r15=0x08000008"));
    assert!(formatted_register_snapshot.contains("cpsr=0x0000001F"));
    assert!(formatted_register_snapshot.contains("spsr=0x00000000"));
}

#[test]
fn register_snapshot_reports_saved_program_status_registers_when_the_current_mode_has_one() {
    let mut register_file = ArmRegisterFile::default();
    let mut irq_program_status_register = ArmProgramStatusRegister::from_bits(0);
    irq_program_status_register.set_privilege_mode(emulation_arm_core::ArmPrivilegeMode::Irq);
    register_file.apply_cpsr(irq_program_status_register).unwrap();
    register_file
        .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xA000_001F))
        .unwrap();

    let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

    assert!(formatted_register_snapshot.contains("cpsr=0x00000012"));
    assert!(formatted_register_snapshot.contains("spsr=0xA000001F"));
}
