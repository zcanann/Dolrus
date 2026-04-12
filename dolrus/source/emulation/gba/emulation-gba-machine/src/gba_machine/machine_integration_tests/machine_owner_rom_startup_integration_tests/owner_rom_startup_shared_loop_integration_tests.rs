use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{build_initialized_owner_rom_shared_loop_prepare_machine, seed_owner_rom_shared_loop_prepare_callback_node};
use super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;

const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0002;
const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0004;

#[test]
fn owner_rom_shared_startup_loop_prepare_helper_dispatches_a_real_callback_node_before_returning_to_the_shared_caller() {
    let mut machine = build_initialized_owner_rom_shared_loop_prepare_machine();

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );

    let reached_shared_startup_loop_prepare_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_prepare_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS), 0x0000_0001);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}
