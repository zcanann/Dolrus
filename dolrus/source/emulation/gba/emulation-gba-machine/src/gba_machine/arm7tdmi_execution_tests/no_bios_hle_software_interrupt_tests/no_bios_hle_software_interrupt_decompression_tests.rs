use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn arm_skip_bios_diff_8bit_unfilter_wram_restores_bytes_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0308u32.to_le_bytes());
    rom_bytes[0x0104] = 0x10;
    rom_bytes[0x0105] = 0x05;
    rom_bytes[0x0106] = 0xF0;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_01A0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_01A0,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_01A0).unwrap(), 0x10);
    assert_eq!(machine.memory_map.read_u8(0x0200_01A1).unwrap(), 0x15);
    assert_eq!(machine.memory_map.read_u8(0x0200_01A2).unwrap(), 0x05);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0107);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_01A3);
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
fn thumb_skip_bios_diff_8bit_unfilter_vram_packs_halfwords_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0080;
    let destination_address = 0x0600_0040;
    write_halfword(&mut machine, instruction_address, THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0408);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0xA1)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0xEE)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x22)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0xB2A1);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0xC2A0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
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
fn arm_skip_bios_diff_16bit_unfilter_restores_halfwords_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIFF_16BIT_UNFILTER_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0408u32.to_le_bytes());
    rom_bytes[0x0104..0x0106].copy_from_slice(&0x1234u16.to_le_bytes());
    rom_bytes[0x0106..0x0108].copy_from_slice(&0x0102u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_01C0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIFF_16BIT_UNFILTER_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
            source_address: 0x0800_0100,
            destination_address: 0x0200_01C0,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_01C0), 0x1234);
    assert_eq!(read_halfword(&mut machine, 0x0200_01C2), 0x1336);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_01C4);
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
fn arm_skip_bios_lz77_uncomp_wram_copies_uncompressed_bytes_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_LZ77_UNCOMP_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0310u32.to_le_bytes());
    rom_bytes[0x0104] = 0x00;
    rom_bytes[0x0105] = 0x12;
    rom_bytes[0x0106] = 0x34;
    rom_bytes[0x0107] = 0x56;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0100)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_LZ77_UNCOMP_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0100,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0100).unwrap(), 0x12);
    assert_eq!(machine.memory_map.read_u8(0x0200_0101).unwrap(), 0x34);
    assert_eq!(machine.memory_map.read_u8(0x0200_0102).unwrap(), 0x56);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0103);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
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
fn arm_skip_bios_lz77_uncomp_wram_decodes_compressed_block_bytes_in_bios_order() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_LZ77_UNCOMP_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_1510u32.to_le_bytes());
    rom_bytes[0x0104] = 0x00;
    rom_bytes[0x0105] = 0x41;
    rom_bytes[0x0106] = 0x42;
    rom_bytes[0x0107] = 0x43;
    rom_bytes[0x0108] = 0x44;
    rom_bytes[0x0109] = 0x45;
    rom_bytes[0x010A] = 0x46;
    rom_bytes[0x010B] = 0x47;
    rom_bytes[0x010C] = 0x48;
    rom_bytes[0x010D] = 0x00;
    rom_bytes[0x010E] = 0x49;
    rom_bytes[0x010F] = 0x4A;
    rom_bytes[0x0110] = 0x4B;
    rom_bytes[0x0111] = 0x4C;
    rom_bytes[0x0112] = 0x4D;
    rom_bytes[0x0113] = 0x4E;
    rom_bytes[0x0114] = 0x4F;
    rom_bytes[0x0115] = 0x50;
    rom_bytes[0x0116] = 0x40;
    rom_bytes[0x0117] = 0x51;
    rom_bytes[0x0118] = 0x10;
    rom_bytes[0x0119] = 0x00;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0120)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_LZ77_UNCOMP_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0120,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0120).unwrap(), 0x41);
    assert_eq!(machine.memory_map.read_u8(0x0200_012F).unwrap(), 0x50);
    assert_eq!(machine.memory_map.read_u8(0x0200_0130).unwrap(), 0x51);
    assert_eq!(machine.memory_map.read_u8(0x0200_0131).unwrap(), 0x51);
    assert_eq!(machine.memory_map.read_u8(0x0200_0132).unwrap(), 0x51);
    assert_eq!(machine.memory_map.read_u8(0x0200_0133).unwrap(), 0x51);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_011A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0135);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_lz77_uncomp_wram_instruction_step_includes_estimated_bios_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, ARM_LZ77_UNCOMP_WRAM_OPCODE);
    write_word(&mut machine, 0x0200_0100, 0x0000_0310);
    machine.memory_map.write_u8(0x0200_0104, 0x00).unwrap();
    machine.memory_map.write_u8(0x0200_0105, 0x12).unwrap();
    machine.memory_map.write_u8(0x0200_0106, 0x34).unwrap();
    machine.memory_map.write_u8(0x0200_0107, 0x56).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0200_0100)?;
            register_file.write_register(1, 0x0200_0180)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 168);
}

#[test]
fn arm_skip_bios_huff_uncomp_expands_eight_bit_symbols_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_HUFF_UNCOMP_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0428u32.to_le_bytes());
    rom_bytes[0x0104] = 0x01;
    rom_bytes[0x0105] = 0xC0;
    rom_bytes[0x0106] = 0x11;
    rom_bytes[0x0107] = 0x22;
    rom_bytes[0x0108..0x010C].copy_from_slice(&0x5000_0000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0160)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_HUFF_UNCOMP_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0160,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_0160), 0x2211_2211);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_010C);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0164);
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
fn thumb_skip_bios_huff_uncomp_expands_four_bit_symbols_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0200_0180;
    write_halfword(&mut machine, instruction_address, THUMB_HUFF_UNCOMP_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0444);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xC0)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x0A)
        .unwrap();
    write_word(&mut machine, compressed_source_address + 8, 0x5A00_0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_HUFF_UNCOMP_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_word(&mut machine, destination_address), 0x1A1A_A1A1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 12);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_skip_bios_huff_uncomp_allows_unaligned_declared_output_byte_count() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_HUFF_UNCOMP_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0328u32.to_le_bytes());
    rom_bytes[0x0104] = 0x01;
    rom_bytes[0x0105] = 0xC0;
    rom_bytes[0x0106] = 0x11;
    rom_bytes[0x0107] = 0x22;
    rom_bytes[0x0108..0x010C].copy_from_slice(&0x5000_0000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0170)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_HUFF_UNCOMP_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0170,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_0170), 0x2211_2211);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_010C);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0174);

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_huff_uncomp_consumes_multiple_bitstream_words_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_HUFF_UNCOMP_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_2428u32.to_le_bytes());
    rom_bytes[0x0104] = 0x01;
    rom_bytes[0x0105] = 0xC0;
    rom_bytes[0x0106] = 0x11;
    rom_bytes[0x0107] = 0x22;
    rom_bytes[0x0108..0x010C].copy_from_slice(&0x5555_5555u32.to_le_bytes());
    rom_bytes[0x010C..0x0110].copy_from_slice(&0x5000_0000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_01A0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_HUFF_UNCOMP_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: 0x0800_0100,
            destination_address: 0x0200_01A0,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_01A0), 0x2211_2211);
    assert_eq!(read_word(&mut machine, 0x0200_01B0), 0x2211_2211);
    assert_eq!(read_word(&mut machine, 0x0200_01C0), 0x2211_2211);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0110);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_01C4);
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
fn thumb_skip_bios_lz77_uncomp_vram_packs_halfwords_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0600_0000;
    write_halfword(&mut machine, instruction_address, THUMB_LZ77_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0410);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xA1)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0xB2)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0xC3)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 8, 0xD4)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_LZ77_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0xB2A1);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0xD4C3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 9);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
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
fn thumb_skip_bios_lz77_uncomp_vram_decodes_compressed_block_bytes_in_bios_order() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0600_0020;
    write_halfword(&mut machine, instruction_address, THUMB_LZ77_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_1410);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x41)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x42)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x43)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 8, 0x44)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 9, 0x45)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 10, 0x46)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 11, 0x47)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 12, 0x48)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 13, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 14, 0x49)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 15, 0x4A)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 16, 0x4B)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 17, 0x4C)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 18, 0x4D)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 19, 0x4E)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 20, 0x4F)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 21, 0x50)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 22, 0x80)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 23, 0x10)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 24, 0x00)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_LZ77_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x4241);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x4443);
    assert_eq!(read_halfword(&mut machine, destination_address + 4), 0x4645);
    assert_eq!(read_halfword(&mut machine, destination_address + 6), 0x4847);
    assert_eq!(read_halfword(&mut machine, destination_address + 8), 0x4A49);
    assert_eq!(read_halfword(&mut machine, destination_address + 10), 0x4C4B);
    assert_eq!(read_halfword(&mut machine, destination_address + 12), 0x4E4D);
    assert_eq!(read_halfword(&mut machine, destination_address + 14), 0x504F);
    assert_eq!(read_halfword(&mut machine, destination_address + 16), 0x5050);
    assert_eq!(read_halfword(&mut machine, destination_address + 18), 0x5050);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 25);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 20);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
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
fn thumb_skip_bios_lz77_uncomp_vram_instruction_step_includes_estimated_bios_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0600_0000;
    write_halfword(&mut machine, instruction_address, THUMB_LZ77_UNCOMP_VRAM_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0410);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xA1)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0xB2)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0xC3)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 8, 0xD4)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 194);
}

#[test]
fn arm_skip_bios_rl_uncomp_wram_expands_runs_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_RL_UNCOMP_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0430u32.to_le_bytes());
    rom_bytes[0x0104] = 0x81;
    rom_bytes[0x0105] = 0x5A;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0120)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_RL_UNCOMP_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RlUnCompWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0120,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0120).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0121).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0122).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0123).unwrap(), 0x5A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0106);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0124);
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
fn thumb_skip_bios_rl_uncomp_vram_zero_pads_to_a_word_boundary_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0060;
    let destination_address = 0x0600_0020;
    write_halfword(&mut machine, instruction_address, THUMB_RL_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0230);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x22)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_RL_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x2211);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 7);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn thumb_skip_bios_rl_uncomp_vram_mixes_literal_and_repeated_blocks_before_word_padding() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0080;
    let destination_address = 0x0600_0040;
    write_halfword(&mut machine, instruction_address, THUMB_RL_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0630);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x22)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x81)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 8, 0x33)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_RL_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x2211);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x3333);
    assert_eq!(read_halfword(&mut machine, destination_address + 4), 0x3333);
    assert_eq!(read_halfword(&mut machine, destination_address + 6), 0x0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 9);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 8);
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
fn arm_skip_bios_diff_16bit_unfilter_instruction_step_includes_fixed_bios_return_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0100;
    write_word(&mut machine, instruction_address, ARM_DIFF_16BIT_UNFILTER_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0408);
    write_halfword(&mut machine, compressed_source_address + 4, 0x1234);
    write_halfword(&mut machine, compressed_source_address + 6, 0x0102);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, 0x0200_01C0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 66);
}

#[test]
fn arm_skip_bios_huff_uncomp_instruction_step_includes_fixed_bios_return_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0100;
    let destination_address = 0x0200_0180;
    write_word(&mut machine, instruction_address, ARM_HUFF_UNCOMP_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0428);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xC0)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x22)
        .unwrap();
    write_word(&mut machine, compressed_source_address + 8, 0x5000_0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 66);
}

#[test]
fn thumb_skip_bios_rl_uncomp_vram_instruction_step_includes_fixed_bios_return_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0060;
    let destination_address = 0x0600_0020;
    write_halfword(&mut machine, instruction_address, THUMB_RL_UNCOMP_VRAM_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0230);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x22)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 57);
}
