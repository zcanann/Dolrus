use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, write_halfword};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::machine_builders::build_initialized_owner_rom_startup_loop_front_machine;

pub(in super::super) struct OwnerRomSecondServiceLaneTransitionCase {
    pub(in super::super) active_flag_mask: u8,
    pub(in super::super) limit_address: u32,
    pub(in super::super) tick_address: u32,
    pub(in super::super) accumulator_address: u32,
    pub(in super::super) shadow_address: Option<u32>,
    pub(in super::super) target_address: u32,
    pub(in super::super) delta_address: u32,
    pub(in super::super) seed_limit: u8,
    pub(in super::super) seed_tick: u8,
    pub(in super::super) seed_accumulator: u16,
    pub(in super::super) seed_shadow: Option<u16>,
    pub(in super::super) seed_target: u16,
    pub(in super::super) expected_accumulator: u16,
    pub(in super::super) expected_shadow: Option<u16>,
    pub(in super::super) expected_tick: u8,
}

pub(in super::super) fn assert_owner_rom_second_service_lane_transition(lane_transition_case: OwnerRomSecondServiceLaneTransitionCase) {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, true, false, false);

    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, lane_transition_case.active_flag_mask)
        .unwrap();
    machine
        .memory_map
        .write_u8(lane_transition_case.limit_address, lane_transition_case.seed_limit)
        .unwrap();
    machine
        .memory_map
        .write_u8(lane_transition_case.tick_address, lane_transition_case.seed_tick)
        .unwrap();
    write_halfword(&mut machine, lane_transition_case.accumulator_address, lane_transition_case.seed_accumulator);
    if let Some(shadow_address) = lane_transition_case.shadow_address {
        write_halfword(&mut machine, shadow_address, lane_transition_case.seed_shadow.unwrap());
    }
    write_halfword(&mut machine, lane_transition_case.target_address, lane_transition_case.seed_target);
    write_halfword(&mut machine, lane_transition_case.delta_address, 0x0000);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, lane_transition_case.accumulator_address),
        lane_transition_case.expected_accumulator
    );
    if let Some(shadow_address) = lane_transition_case.shadow_address {
        assert_eq!(read_halfword(&machine, shadow_address), lane_transition_case.expected_shadow.unwrap());
    }
    assert_eq!(
        machine
            .memory_map
            .read_u8(lane_transition_case.tick_address)
            .unwrap(),
        lane_transition_case.expected_tick
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & lane_transition_case.active_flag_mask,
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_no_pending_dma(&machine);
}
