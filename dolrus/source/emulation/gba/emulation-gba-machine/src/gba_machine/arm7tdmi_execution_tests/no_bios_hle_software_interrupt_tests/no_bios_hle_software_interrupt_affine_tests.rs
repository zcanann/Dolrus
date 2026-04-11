use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn arm_skip_bios_bg_affine_set_writes_affine_parameters_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_BG_AFFINE_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_1800u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0000_2000u32.to_le_bytes());
    rom_bytes[0x0108..0x010A].copy_from_slice(&4u16.to_le_bytes());
    rom_bytes[0x010A..0x010C].copy_from_slice(&6u16.to_le_bytes());
    rom_bytes[0x010C..0x010E].copy_from_slice(&0x0200u16.to_le_bytes());
    rom_bytes[0x010E..0x0110].copy_from_slice(&0x0100u16.to_le_bytes());
    rom_bytes[0x0110..0x0112].copy_from_slice(&0u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0200)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_BG_AFFINE_SET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BgAffineSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0200,
            transform_count: 1,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_0200), 0x0200);
    assert_eq!(read_halfword(&mut machine, 0x0200_0202), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0204), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0206), 0x0100);
    assert_eq!(read_word(&mut machine, 0x0200_0208), 0x0000_1000);
    assert_eq!(read_word(&mut machine, 0x0200_020C), 0x0000_1A00);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0200);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_obj_affine_set_respects_destination_stride_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_OBJ_AFFINE_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0102].copy_from_slice(&0x0100u16.to_le_bytes());
    rom_bytes[0x0102..0x0104].copy_from_slice(&0x0200u16.to_le_bytes());
    rom_bytes[0x0104..0x0106].copy_from_slice(&0x4000u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0240)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(3, 8)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_OBJ_AFFINE_SET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ObjAffineSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0240,
            transform_count: 1,
            destination_stride: 8,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_0240), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0248), 0xFF00);
    assert_eq!(read_halfword(&mut machine, 0x0200_0250), 0x0200);
    assert_eq!(read_halfword(&mut machine, 0x0200_0258), 0x0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0240);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn arm_skip_bios_bg_affine_set_instruction_step_includes_hle_affine_memory_traffic_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0200;
    write_word(&mut machine, instruction_address, ARM_BG_AFFINE_SET_OPCODE);
    write_word(&mut machine, source_address, 0x0000_1800);
    write_word(&mut machine, source_address + 4, 0x0000_2000);
    write_halfword(&mut machine, source_address + 8, 4);
    write_halfword(&mut machine, source_address + 10, 6);
    write_halfword(&mut machine, source_address + 12, 0x0200);
    write_halfword(&mut machine, source_address + 14, 0x0100);
    write_halfword(&mut machine, source_address + 16, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 124);
}

#[test]
fn arm_skip_bios_obj_affine_set_instruction_step_includes_hle_affine_memory_traffic_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0240;
    write_word(&mut machine, instruction_address, ARM_OBJ_AFFINE_SET_OPCODE);
    write_halfword(&mut machine, source_address, 0x0100);
    write_halfword(&mut machine, source_address + 2, 0x0200);
    write_halfword(&mut machine, source_address + 4, 0x4000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(3, 8)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 90);
}
