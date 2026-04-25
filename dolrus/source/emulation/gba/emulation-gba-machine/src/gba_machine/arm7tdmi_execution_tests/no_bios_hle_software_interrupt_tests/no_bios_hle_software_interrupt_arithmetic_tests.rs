use super::no_bios_hle_software_interrupt_test_support::*;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode};

#[test]
fn arm_skip_bios_div_updates_r0_r1_and_r3_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIV_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIV_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Div { numerator: 42, denominator: 5 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 2);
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
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_div_decodes_conditional_gba_swi_immediate_from_high_byte() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, ARM_CONDITIONAL_GBA_DIV_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), ARM_CONDITIONAL_GBA_DIV_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Div { numerator: 42, denominator: 5 })
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 8);
}

#[test]
fn thumb_skip_bios_div_arm_swaps_operands_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_DIV_ARM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 3)?;
            register_file.write_register(1, (-20i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_DIV_ARM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::DivArm {
            numerator: (-20i32) as u32,
            denominator: 3,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), (-6i32) as u32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), (-2i32) as u32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 6);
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
fn arm_skip_bios_div_instruction_step_includes_bios_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, ARM_DIV_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 56);
}

#[test]
fn arm_skip_bios_sqrt_updates_r0_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SQRT_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 144)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_SQRT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Sqrt { input: 144 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 12);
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
fn arm_skip_bios_sqrt_instruction_step_includes_bios_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, ARM_SQRT_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 144)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 161);
}

#[test]
fn thumb_skip_bios_arc_tan_updates_scratch_registers_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_ARC_TAN_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_ARC_TAN_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ArcTan { input: 0 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_A2F9);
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
fn thumb_skip_bios_arc_tan_instruction_step_includes_bios_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_ARC_TAN_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 48);
}

#[test]
fn arm_skip_bios_arc_tan2_handles_axis_inputs_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_ARC_TAN2_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, (-1i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_ARC_TAN2_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ArcTan2 { x: 0, y: (-1i32) as u32 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_C000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), (-1i32) as u32);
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
fn thumb_skip_bios_arc_tan2_axis_instruction_step_includes_fast_axis_stall_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, 0xDF0A);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, (-1i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 14);
}

#[test]
fn thumb_skip_bios_get_bios_checksum_sets_expected_registers_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_GET_BIOS_CHECKSUM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_GET_BIOS_CHECKSUM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::GetBiosChecksum)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), GBA_OFFICIAL_BIOS_CHECKSUM);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), GBA_FIRMWARE_BIOS_BYTE_COUNT as u32);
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
fn thumb_skip_bios_get_bios_checksum_instruction_step_includes_fixed_bios_return_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_GET_BIOS_CHECKSUM_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 57);
}

#[test]
fn no_bios_hle_software_interrupts_refresh_the_external_bios_window_prefetch_pattern() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_GET_BIOS_CHECKSUM_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0BB0, Arm7tdmiMemoryAccessWidth::Word, false)
            .unwrap(),
        GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0BB0, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0x2004
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0BB2, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0x2004
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0492, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0x2004
    );
}

#[test]
fn arm_skip_bios_midi_key_2_freq_reads_the_key_argument_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_MIDI_KEY_2_FREQ_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0000_8000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 192)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, 0xCAFE_BABE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_MIDI_KEY_2_FREQ_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address: 0x0800_0100,
            pitch: 192,
            fractional_key: 0,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0001_0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 192);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xCAFE_BABE);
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
fn thumb_skip_bios_midi_key_2_freq_uses_fractional_pitch_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let key_argument_address = 0x0200_0040;
    write_halfword(&mut machine, instruction_address, THUMB_MIDI_KEY_2_FREQ_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, key_argument_address + 4, 0x0000_6000);
    let expected_frequency = midi_key_2_freq_expected(0x0000_6000, 180, 128);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, key_argument_address)?;
            register_file.write_register(1, 180)?;
            register_file.write_register(2, 128)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_MIDI_KEY_2_FREQ_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address,
            pitch: 180,
            fractional_key: 128,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), expected_frequency);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 180);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 128);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x1234_5678);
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
fn recent_hle_software_interrupt_state_coalesces_repeated_identical_entries() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIV_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let _first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();
    let _second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();

    assert_eq!(recent_hle_software_interrupt_state.entries().len(), 1);
    assert_eq!(
        recent_hle_software_interrupt_state.entries()[0],
        crate::GbaMachineRecentHleSoftwareInterruptEntry::new(ArmExecutionMode::Arm, 0x0800_0000, 2, "Div(num=0x0000002A,den=0x00000005)",)
    );
}

#[test]
fn arm_skip_bios_hle_software_interrupt_populates_supervisor_lr_and_spsr() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIV_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut caller_program_status_register = register_file.program_status_register();
            caller_program_status_register.set_zero(true);
            caller_program_status_register.set_carry(true);
            register_file.apply_cpsr(caller_program_status_register)?;
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7EE0)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0xDEAD_BEEF)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIV_OPCODE);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, 0x0300_7EE0);
            assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX)?, 0x0800_0004);
            let saved_program_status_register = register_file.saved_program_status_register()?;
            assert_eq!(saved_program_status_register.execution_mode(), ArmExecutionMode::Arm);
            assert_eq!(saved_program_status_register.try_privilege_mode()?, ArmPrivilegeMode::System);
            assert!(saved_program_status_register.zero());
            assert!(saved_program_status_register.carry());
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
}

#[test]
fn thumb_skip_bios_hle_software_interrupt_populates_supervisor_lr_and_spsr() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_DIV_ARM_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut caller_program_status_register = register_file.program_status_register();
            caller_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            caller_program_status_register.set_negative(true);
            caller_program_status_register.set_overflow(true);
            register_file.apply_cpsr(caller_program_status_register)?;
            register_file.write_register(0, 3)?;
            register_file.write_register(1, (-20i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7EC0)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0xFEED_BEEF)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.apply_cpsr(caller_program_status_register)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_DIV_ARM_OPCODE));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, 0x0300_7EC0);
            assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX)?, instruction_address + 2);
            let saved_program_status_register = register_file.saved_program_status_register()?;
            assert_eq!(saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);
            assert_eq!(saved_program_status_register.try_privilege_mode()?, ArmPrivilegeMode::System);
            assert!(saved_program_status_register.negative());
            assert!(saved_program_status_register.overflow());
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.apply_cpsr(saved_program_status_register)
        })
        .unwrap();
}
