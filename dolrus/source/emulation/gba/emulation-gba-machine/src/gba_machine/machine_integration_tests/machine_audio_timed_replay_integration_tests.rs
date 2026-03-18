use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_audio::GbaAudioStereoSample;
use emulation_gba_io::{
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
};

use super::super::GbaMachine;
use super::machine_test_support::{GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, read_io_halfword, write_word};

const AUDIO_CONTROL_HALFWORD_STORE_OPCODE: u32 = 0xE1C0_10B0;

#[test]
fn cpu_sound1_restart_halfword_stores_replay_audio_state_changes_after_the_store_cycle_boundary() {
    let instruction_cycle_count = {
        let mut probe_machine = build_sound1_restart_halfword_store_test_machine();
        probe_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count()
    };
    assert!(instruction_cycle_count > 4);

    let mut machine = build_sound1_restart_halfword_store_test_machine();

    let first_step_outcome = machine.step(instruction_cycle_count).unwrap();
    let first_mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(first_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(first_mixed_sample, GbaAudioStereoSample::default());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0081);

    machine.arm7tdmi_execution_enabled = false;
    let second_step_outcome = machine.step(4).unwrap();
    let second_mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(second_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(second_mixed_sample, GbaAudioStereoSample::new(5_760, 0));
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0081);
}

fn build_sound1_restart_halfword_store_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1C00;
    let sound1_restart_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET);
    let sound1_restart_control_value = 0x87FF;

    write_word(&mut machine, instruction_address, AUDIO_CONTROL_HALFWORD_STORE_OPCODE);
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x1070,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0001,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xF0C0,
            )
        })
        .unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, sound1_restart_control_address)?;
            register_file.write_register(1, sound1_restart_control_value)
        })
        .unwrap();

    machine
}
