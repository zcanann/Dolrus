use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn arm_skip_bios_cpu_set_copies_words_into_ewram_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_CPU_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x5566_7788u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0100)?;
            register_file.write_register(2, 0x0400_0002)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_CPU_SET_OPCODE);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0100,
            control: 0x0400_0002,
        })
    ));
    assert_eq!(read_word(&mut machine, 0x0200_0100), 0x1122_3344);
    assert_eq!(read_word(&mut machine, 0x0200_0104), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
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
fn thumb_skip_bios_cpu_set_copies_halfwords_from_aligned_addresses_without_writeback() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0041;
    let destination_address = 0x0200_0101;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_SET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_halfword(&mut machine, source_address & !1, 0x1122);
    write_halfword(&mut machine, (source_address & !1) + 2, 0x3344);
    write_halfword(&mut machine, (source_address & !1) + 4, 0x5566);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0000_0003)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_CPU_SET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address,
            destination_address,
            control: 0x0000_0003,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address & !1), 0x1122);
    assert_eq!(read_halfword(&mut machine, (destination_address & !1) + 2), 0x3344);
    assert_eq!(read_halfword(&mut machine, (destination_address & !1) + 4), 0x5566);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn thumb_skip_bios_cpu_set_halfword_fill_uses_aligned_addresses_without_writeback() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0061;
    let destination_address = 0x0200_0121;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_SET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_halfword(&mut machine, source_address & !1, 0x7E57);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0100_0004)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address,
            destination_address,
            control: 0x0100_0004,
        })
    );
    for transfer_halfword_index in 0..4 {
        assert_eq!(read_halfword(&mut machine, (destination_address & !1) + (transfer_halfword_index * 2)), 0x7E57);
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
}

#[test]
fn thumb_skip_bios_cpu_set_word_fill_does_not_store_past_the_requested_transfer_range() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0061;
    let destination_address = 0x0200_0121;
    let aligned_destination_address = destination_address & !0x3;
    let untouched_boundary_address = aligned_destination_address + 8;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_SET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, source_address & !0x3, 0x7E57_A1B2);
    write_word(&mut machine, untouched_boundary_address, 0x5566_7788);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0500_0002)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address,
            destination_address,
            control: 0x0500_0002,
        })
    );
    assert_eq!(read_word(&mut machine, aligned_destination_address), 0x7E57_A1B2);
    assert_eq!(read_word(&mut machine, aligned_destination_address + 4), 0x7E57_A1B2);
    assert_eq!(read_word(&mut machine, untouched_boundary_address), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), (source_address & !0x3) + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), aligned_destination_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
}

#[test]
fn thumb_skip_bios_cpu_fast_set_fill_rounds_up_to_eight_words_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_FAST_SET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, source_address, 0xA1B2_C3D4);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0100_0001)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_CPU_FAST_SET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuFastSet {
            source_address,
            destination_address,
            control: 0x0100_0001,
        })
    );
    for word_index in 0..8 {
        assert_eq!(read_word(&mut machine, destination_address + (word_index * 4)), 0xA1B2_C3D4);
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), destination_address + 32);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_cpu_set_instruction_step_includes_hle_bios_body_cycles() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_CPU_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x5566_7788u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0100)?;
            register_file.write_register(2, 0x0400_0002)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 122);
}

#[test]
fn thumb_skip_bios_cpu_fast_set_instruction_step_includes_hle_bios_body_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_FAST_SET_OPCODE);
    write_word(&mut machine, source_address, 0xA1B2_C3D4);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0100_0001)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 148);
}

#[test]
fn arm_skip_bios_bit_unpack_expands_packed_two_bit_values_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_BIT_UNPACK_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100] = 0xE4;
    rom_bytes[0x0120..0x0122].copy_from_slice(&1u16.to_le_bytes());
    rom_bytes[0x0122] = 2;
    rom_bytes[0x0123] = 8;
    rom_bytes[0x0124..0x0128].copy_from_slice(&0u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0180)?;
            register_file.write_register(2, 0x0800_0120)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_BIT_UNPACK_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0180,
            info_address: 0x0800_0120,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_0180), 0x0302_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0101);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0184);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0800_0120);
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
fn thumb_skip_bios_bit_unpack_applies_bias_to_zero_values_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0140;
    let info_address = 0x0200_0060;
    write_halfword(&mut machine, instruction_address, THUMB_BIT_UNPACK_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine.memory_map.write_u8(source_address, 0x20).unwrap();
    write_halfword(&mut machine, info_address, 1);
    machine.memory_map.write_u8(info_address + 2, 4).unwrap();
    machine.memory_map.write_u8(info_address + 3, 16).unwrap();
    write_word(&mut machine, info_address + 4, 0x8000_0010);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, info_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_BIT_UNPACK_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address,
            destination_address,
            info_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x0010);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x0012);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address + 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), info_address);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}
