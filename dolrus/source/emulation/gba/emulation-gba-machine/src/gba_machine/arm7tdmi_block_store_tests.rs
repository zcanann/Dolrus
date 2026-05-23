use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_pipeline::{
    EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion,
    EffectGraphExecutableRegionMutability, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind,
    EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
};
use std::sync::Arc;

use super::super::arm7tdmi_rom_block_warmup::GbaMachineArm7tdmiRomBlockWarmupCandidate;
use super::{
    Arm7tdmiBlockExitKind, Arm7tdmiBlockLaneSelector, Arm7tdmiSharedRomBlockMetadata, CachedDecodedInstruction, DecodedArmBlockDataTransferOpcode,
    DecodedBlockOp, DecodedHandlerKind, DecodedInstructionFlags, DecodedMemoryKind, DecodedThumbBlockDataTransferOpcode, DecodedTimingKind,
    GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT, GBA_EWRAM_BYTE_COUNT, GBA_IWRAM_BYTE_COUNT, GbaMachine, GbaMachineArm7tdmiAccessRegion,
    GbaMachineArm7tdmiBlockMemoryPlanKind, GbaMachineArm7tdmiBlockStore, GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiExecutableEffectBlockRun,
    GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    GbaMachineArm7tdmiPreparedRegisterEntryImport, GbaMachineArm7tdmiRegisterOnlyInternalWaitKind, GbaMachineArm7tdmiSharedRomBlockCache,
    GbaMachineArm7tdmiStaticPreparedImageIdentity, arm7tdmi_block_lane_selector_for_execution_address, for_each_static_prepared_payload_entry_import_shard,
};

fn build_test_cartridge_rom() -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; 0x0002_0000];
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00BC] = 3;
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));
    rom_bytes[0x00BD] = 0u8.wrapping_sub(header_sum).wrapping_sub(0x19);
    rom_bytes
}

fn build_test_cartridge_rom_with_entry_word(entry_word: u32) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0x0000..0x0004].copy_from_slice(&entry_word.to_le_bytes());
    rom_bytes
}

#[test]
fn static_prepared_image_identity_is_cached_on_cartridge_load_and_reload() {
    let mut machine = GbaMachine::new().unwrap();
    assert_eq!(machine.static_arm7tdmi_prepared_image_identity(), None);

    let mut rom_bytes = build_test_cartridge_rom_with_entry_word(0xEA00_0000);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let loaded_identity = machine.static_arm7tdmi_prepared_image_identity().unwrap();
    let loaded_visible_rom_bytes = machine
        .memory_map
        .cartridge_visible_rom_bytes()
        .unwrap()
        .unwrap();
    assert_eq!(
        loaded_identity,
        GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(loaded_visible_rom_bytes)
    );

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0001u32.to_le_bytes());
    machine
        .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(&rom_bytes)
        .unwrap();
    let reloaded_identity = machine.static_arm7tdmi_prepared_image_identity().unwrap();
    let reloaded_visible_rom_bytes = machine
        .memory_map
        .cartridge_visible_rom_bytes()
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded_identity,
        GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(reloaded_visible_rom_bytes)
    );
    assert_ne!(loaded_identity, reloaded_identity);
}

fn prepared_direct_memory_payload_op_count_for_execution_block(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> u16 {
    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    let execution_block = machine
        .arm7tdmi_block_store
        .executable_effect_blocks
        .execution_block(execution_block_handle);
    machine
        .prepared_direct_memory_effect_payload_for_payload_handle(execution_block.prepared_direct_memory_payload_handle())
        .op_count()
}

fn build_test_bulk_fill_plan() -> EffectGraphBulkMemoryPlan {
    let bytes = [0u8; 16];
    let snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
        &bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let report = build_effect_graph_audit(vec![
        build_test_memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
        build_test_memory_write(0x0800_0002, None, 1, 2, 4, 4),
    ]);
    let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
    let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
    let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
    let effect_block_handle = bundle.executable_spans()[0]
        .executable_effect_block_handle()
        .expect("fill effect block");

    *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
}

fn build_test_memory_write(
    address: u64,
    next_address: Option<u64>,
    base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    immediate_offset: u32,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        address,
        2,
        EffectInstructionSet::ARM7TDMI_THUMB,
        EffectGraphInstructionClass::MemoryWrite,
        EffectGraphMemoryEffectKind::Write,
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
        next_address,
        EffectGraphInstructionEdges::empty(),
    )
}

#[test]
fn static_prepared_payload_entry_import_shards_preserve_page_local_batches() {
    let register_entry_imports = [
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1002, ArmExecutionMode::Thumb, 1),
    ];
    let block_memory_entry_imports = [
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1004, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 1),
    ];

    let mut shards = Vec::new();
    for_each_static_prepared_payload_entry_import_shard(&register_entry_imports, &block_memory_entry_imports, &[], |payload_entry_import_shard| {
        shards.push(payload_entry_import_shard);
    });

    assert_eq!(shards.len(), 3);
    assert_eq!(shards[0].register_entry_imports(), &register_entry_imports[0..1]);
    assert_eq!(shards[0].block_memory_entry_imports(), &block_memory_entry_imports[0..1]);
    assert_eq!(shards[1].register_entry_imports(), &register_entry_imports[1..3]);
    assert_eq!(shards[1].block_memory_entry_imports(), &block_memory_entry_imports[1..2]);
    assert_eq!(shards[2].register_entry_imports(), &register_entry_imports[0..0]);
    assert_eq!(shards[2].block_memory_entry_imports(), &block_memory_entry_imports[2..3]);
}

#[test]
fn static_prepared_payload_entry_import_shards_split_page_local_order_regressions() {
    let register_entry_imports = [
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1002, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
    ];

    let mut shards = Vec::new();
    for_each_static_prepared_payload_entry_import_shard(&register_entry_imports, &[], &[], |payload_entry_import_shard| {
        shards.push(payload_entry_import_shard);
    });

    assert_eq!(shards.len(), 2);
    assert_eq!(shards[0].register_entry_imports(), &register_entry_imports[0..1]);
    assert_eq!(shards[1].register_entry_imports(), &register_entry_imports[1..2]);
}

fn cached_rom_block_op_count(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> u16 {
    let (lane_selector, local_address) = arm7tdmi_block_lane_selector_for_execution_address(&machine.memory_map, instruction_address, execution_mode)
        .unwrap()
        .unwrap();
    let block_handle = machine
        .arm7tdmi_block_store
        .cached_block_slot_handle(lane_selector, local_address)
        .unwrap()
        .unwrap();
    machine.arm7tdmi_block_store.headers.get(block_handle).op_count
}

fn cached_rom_block_preproved_memory_tail_direct_safe_run_count(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    block_op_offset: usize,
) -> u16 {
    let (lane_selector, local_address) = arm7tdmi_block_lane_selector_for_execution_address(&machine.memory_map, instruction_address, execution_mode)
        .unwrap()
        .unwrap();
    let block_handle = machine
        .arm7tdmi_block_store
        .cached_block_slot_handle(lane_selector, local_address)
        .unwrap()
        .unwrap();
    let header = machine.arm7tdmi_block_store.headers.get(block_handle);
    let first_op_index = usize::try_from(header.first_op_index)
        .unwrap()
        .checked_add(block_op_offset)
        .unwrap();
    machine
        .arm7tdmi_block_store
        .ops
        .preproved_memory_tail_direct_safe_run_op_count(first_op_index)
        .unwrap()
}

#[test]
fn executable_effect_block_lookup_exposes_durable_execution_block_handle() {
    let mut machine = GbaMachine::new().unwrap();

    machine.arm7tdmi_block_store.record_executable_effect_block_run(
        0x0800_0010,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(5),
    );

    let execution_block_handle = machine.execution_block_handle_for_execution_address(0x0800_0010, ArmExecutionMode::Thumb);
    let missing_execution_block_handle = machine.execution_block_handle_for_execution_address(0x0800_0012, ArmExecutionMode::Thumb);

    assert!(!execution_block_handle.is_dummy());
    assert!(missing_execution_block_handle.is_dummy());
    assert_eq!(
        machine
            .execution_block_for_execution_block_handle(execution_block_handle)
            .direct_memory_plan(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(5)
    );
    assert_eq!(
        machine
            .execution_block_for_execution_block_handle(missing_execution_block_handle)
            .direct_memory_plan(),
        None
    );
}

#[test]
fn work_ram_block_lookup_lanes_reserve_full_slot_capacity_up_front() {
    let block_store = GbaMachineArm7tdmiBlockStore::new();

    assert!(
        block_store
            .thumb_iwram
            .has_reserved_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT)
    );
    assert!(
        block_store
            .arm_iwram
            .has_reserved_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT)
    );
    assert!(
        block_store
            .thumb_ewram
            .has_reserved_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT)
    );
    assert!(
        block_store
            .arm_ewram
            .has_reserved_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT)
    );
    assert!(block_store.headers.capacity() >= block_store.work_ram_reserved_page_count().saturating_add(1));
    assert!(
        block_store.ops.capacity()
            >= block_store
                .work_ram_reserved_page_count()
                .saturating_mul(super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT)
    );
    assert!(block_store.builder_ops.capacity() >= super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT);
}

#[test]
fn cartridge_load_reserves_bounded_rom_block_capacity() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_bytes = build_test_cartridge_rom();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let reserved_byte_count = (rom_bytes.len() as u32).min(GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT);
    assert!(
        machine
            .arm7tdmi_block_store
            .thumb_rom
            .has_reserved_slot_capacity_for_byte_len(reserved_byte_count)
    );
    assert!(
        machine
            .arm7tdmi_block_store
            .arm_rom
            .has_reserved_slot_capacity_for_byte_len(reserved_byte_count)
    );
}

#[test]
fn non_empty_static_prepared_payload_import_builder_drops_empty_payload_batches() {
    let machine = GbaMachine::new().unwrap();

    let payload_imports = machine.build_non_empty_static_arm7tdmi_prepared_payload_imports(
        &[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            0x0800_1000,
            ArmExecutionMode::Thumb,
            1,
        )],
        &[],
        &[],
    );

    assert!(payload_imports.is_none());
}

#[test]
fn runtime_game_pak_fetch_clear_preserves_static_prepared_block_memory_imports() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_1000;
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(
        instruction_address,
        ArmExecutionMode::Thumb,
        3,
    )]);

    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(instruction_address, ArmExecutionMode::Thumb)
            .op_count(),
        3
    );

    machine.clear_machine_owned_game_pak_runtime_fetch_state_preserving_static_imports();

    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(instruction_address, ArmExecutionMode::Thumb)
            .op_count(),
        3
    );

    machine.clear_machine_owned_game_pak_fetch_state();

    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(instruction_address, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
}

#[test]
fn shared_rom_metadata_publishes_without_preproof_mutation_hooks() {
    let block_op = DecodedBlockOp {
        flags: DecodedInstructionFlags::default(),
        handler_kind: DecodedHandlerKind::ThumbDataProcessing,
        instruction_address: 0x0800_0000,
        memory_kind: DecodedMemoryKind::RegisterOnly,
        arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
        raw_opcode_bits: 0x1C40,
        thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        timing_kind: DecodedTimingKind::default(),
    };
    let metadata = Arm7tdmiSharedRomBlockMetadata::new(
        0x0800_0000,
        ArmExecutionMode::Thumb,
        Arm7tdmiBlockExitKind::MaxOpCount,
        vec![
            block_op,
            DecodedBlockOp {
                instruction_address: 0x0800_0002,
                ..block_op
            },
        ],
    )
    .unwrap();

    assert_eq!(metadata.preproof_metadata.runtime_safe_run_op_counts.as_ref(), &[0, 0]);
    assert_eq!(
        metadata
            .preproof_metadata
            .memory_tail_direct_safe_run_op_counts
            .as_ref(),
        &[0, 0]
    );
}

#[test]
fn shared_common_visible_rom_block_cache_reuses_conservative_block_metadata_across_machines() {
    let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
    let rom_bytes = build_test_cartridge_rom_with_entry_word(0x1C49_1C00);
    let mut first_machine = GbaMachine::new().unwrap();
    let mut second_machine = GbaMachine::new().unwrap();
    first_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    second_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    first_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
    second_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
    first_machine.set_arm7tdmi_performance_counters_enabled(true);
    second_machine.set_arm7tdmi_performance_counters_enabled(true);

    let first_instruction = first_machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();
    let second_instruction = second_machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();

    assert_eq!(first_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C00));
    assert_eq!(second_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C00));
    assert_eq!(shared_rom_block_cache.thumb_rom.cached_entry_count(), 1);
    assert_eq!(first_machine.cached_arm7tdmi_block_count(), 1);
    assert_eq!(second_machine.cached_arm7tdmi_block_count(), 1);
    assert_eq!(
        first_machine
            .arm7tdmi_performance_counters()
            .rom_block_compile_attempt_count(),
        1
    );
    assert_eq!(
        second_machine
            .arm7tdmi_performance_counters()
            .rom_block_compile_attempt_count(),
        0
    );
}

#[test]
fn shared_rom_metadata_commit_keeps_installed_static_prepared_image_shared() {
    let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
    let rom_bytes = build_test_cartridge_rom_with_entry_word(0x1C49_1C00);
    let mut source_machine = GbaMachine::new().unwrap();
    let mut target_machine = GbaMachine::new().unwrap();
    source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    target_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    source_machine
        .arm7tdmi_block_store
        .record_unprepared_static_arm7tdmi_effect_block_run_for_test(
            0x0800_0100,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
    let imported_image = source_machine
        .arm7tdmi_block_store
        .executable_effect_blocks
        .imported_static_prepared_image(source_machine.static_arm7tdmi_prepared_image_identity());

    target_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
    assert!(target_machine.install_static_arm7tdmi_imported_prepared_image(imported_image));
    assert!(
        target_machine
            .arm7tdmi_block_store
            .executable_effect_blocks
            .has_shared_static_prepared_image()
    );

    let decoded_instruction = target_machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();

    assert_eq!(decoded_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C00));
    assert_eq!(shared_rom_block_cache.thumb_rom.cached_entry_count(), 1);
    assert!(
        target_machine
            .arm7tdmi_block_store
            .executable_effect_blocks
            .has_shared_static_prepared_image()
    );
}

#[test]
fn executable_effect_block_run_recording_keeps_installed_static_prepared_image_shared() {
    let rom_bytes = build_test_cartridge_rom_with_entry_word(0x1C49_1C00);
    let mut source_machine = GbaMachine::new().unwrap();
    let mut target_machine = GbaMachine::new().unwrap();
    source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    target_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    source_machine
        .arm7tdmi_block_store
        .record_unprepared_static_arm7tdmi_effect_block_run_for_test(
            0x0800_0100,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
    let imported_image = source_machine
        .arm7tdmi_block_store
        .executable_effect_blocks
        .imported_static_prepared_image(source_machine.static_arm7tdmi_prepared_image_identity());

    assert!(target_machine.install_static_arm7tdmi_imported_prepared_image(imported_image));
    target_machine
        .arm7tdmi_block_store
        .record_executable_effect_block_run(
            0x0800_0200,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2),
        );

    assert!(
        target_machine
            .arm7tdmi_block_store
            .executable_effect_blocks
            .has_shared_static_prepared_image()
    );
    assert!(
        target_machine
            .execution_block_handle_for_execution_address(0x0800_0200, ArmExecutionMode::Thumb)
            .is_dummy()
    );
}

#[test]
fn rom_block_warmup_candidate_can_upgrade_existing_shared_rom_block_past_default_compile_limit() {
    let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
    let mut rom_bytes = build_test_cartridge_rom();
    for instruction_offset in (0..192).step_by(2) {
        rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
    }
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));

    machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();
    assert_eq!(
        cached_rom_block_op_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
        super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16
    );

    let warmed = machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            96,
        ))
        .unwrap();

    assert!(warmed);
    assert_eq!(cached_rom_block_op_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb), 96);
    assert_eq!(shared_rom_block_cache.thumb_rom.cached_entry_count(), 1);
}

#[test]
fn committed_rom_block_cache_aliases_can_enter_at_interior_instruction_addresses() {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C49u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C92u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();
    machine.arm7tdmi_active_block_cursor = Default::default();
    let interior_instruction = machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0004)
        .unwrap();

    assert_eq!(interior_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C92));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
}

#[test]
fn trusted_register_only_run_rejects_stale_active_cursor() {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C49u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C92u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let active_block_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap()
        .expect("active tail cursor");
    machine.arm7tdmi_active_block_cursor = Default::default();

    assert!(
        machine
            .peek_trusted_active_arm7tdmi_block_tail_run(active_block_tail_cursor, 8)
            .is_none()
    );
}

#[test]
fn rom_block_warmup_candidate_marks_existing_aliased_block_from_candidate_address() {
    let mut rom_bytes = build_test_cartridge_rom();
    for instruction_offset in (0..16).step_by(2) {
        rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
    }
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb),
        0
    );
    assert_eq!(
        machine
            .prepared_register_effect_payload_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );

    let warmed = machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            0x0800_0002,
            ArmExecutionMode::Thumb,
            2,
        ))
        .unwrap();

    assert!(warmed);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .ops
            .preproved_runtime_safe_run_op_counts[0..3],
        [0, 2, 1]
    );
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0002, ArmExecutionMode::Thumb)
            .register_tape(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(7)
    );
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb),
        8
    );
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb),
        7
    );
    assert_eq!(
        machine
            .prepared_register_effect_payload_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb)
            .op_count(),
        7
    );
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0004, ArmExecutionMode::Thumb)
            .register_tape(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(6)
    );
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0004, ArmExecutionMode::Thumb),
        6
    );
    assert_eq!(
        machine
            .prepared_register_effect_payload_for_execution_address(0x0800_0004, ArmExecutionMode::Thumb)
            .op_count(),
        6
    );
    machine
        .arm7tdmi_block_store
        .ops
        .preproved_runtime_safe_run_op_counts[1] = 0;
    let register_tape_tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0002)
        .unwrap();
    assert_eq!(
        machine
            .executable_effect_block_runs_for_active_tail_cursor(register_tape_tail_cursor)
            .register_tape()
            .map(GbaMachineArm7tdmiExecutableEffectBlockRun::op_count)
            .unwrap_or_default(),
        7
    );
}

#[test]
fn rom_block_compile_does_not_import_prepared_direct_memory_from_foreground_decode() {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6041u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();

    let prepared_entry = machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::None);
    assert_eq!(prepared_entry.op_count(), 0);
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
        0
    );
    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0002, ArmExecutionMode::Thumb),
        0
    );
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb),
        0
    );
}

#[test]
fn staged_rom_block_warmup_returns_prepared_imports_without_publishing_them() {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x6800u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C49u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let outcome = machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();

    assert!(outcome.warmed());
    assert_eq!(outcome.direct_safe_memory_plan_run_op_count(), 2);
    assert_eq!(outcome.prepared_register_entry_imports().len(), 1);
    assert_eq!(outcome.prepared_register_entry_imports()[0].instruction_address(), 0x0800_0004);
    assert_eq!(outcome.prepared_register_entry_imports()[0].execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(outcome.prepared_register_entry_imports()[0].op_count(), 1);
    assert_eq!(outcome.prepared_block_memory_entry_imports().len(), 2);
    assert_eq!(
        outcome.prepared_block_memory_entry_imports()[0],
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
        )
    );
    assert_eq!(
        outcome.prepared_block_memory_entry_imports()[1],
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            0x0800_0002,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
        )
    );

    let prepared_entry = machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::None);
    assert_eq!(prepared_entry.op_count(), 0);
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
        0
    );

    machine.import_arm7tdmi_rom_block_warmup_prepared_entries(&outcome);

    let prepared_entry = machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory);
    assert_eq!(prepared_entry.op_count(), 3);
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
        3
    );
}

#[test]
fn preproved_memory_tail_warmup_reports_entry_direct_safe_memory_run_count() {
    let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x6800u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C49u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));

    let outcome = machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();

    assert!(outcome.warmed());
    assert_eq!(outcome.direct_safe_memory_plan_run_op_count(), 2);
    assert_eq!(
        cached_rom_block_preproved_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 0),
        2
    );
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0000, ArmExecutionMode::Thumb)
            .direct_memory_plan(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2)
    );
    let prepared_entry = machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory);
    assert_eq!(prepared_entry.op_count(), 3);
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb),
        0
    );
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb),
        0
    );
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
        3
    );
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0002, ArmExecutionMode::Thumb)
            .direct_memory_plan(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(1)
    );
    let prepared_tail_entry = machine.prepared_memory_entry_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb);
    assert_eq!(prepared_tail_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory);
    assert_eq!(prepared_tail_entry.op_count(), 2);
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&machine, 0x0800_0002, ArmExecutionMode::Thumb),
        2
    );
    assert_eq!(
        machine
            .arm7tdmi_block_store
            .ops
            .preproved_runtime_safe_run_op_counts[0..3],
        [2, 1, 0]
    );
    machine.clear_active_arm7tdmi_block_cursor();
    let activated_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap()
        .unwrap();
    assert_eq!(activated_tail_cursor.instruction_address(), 0x0800_0000);
    assert_eq!(activated_tail_cursor.remaining_runtime_safe_op_count(), 3);
    assert_eq!(activated_tail_cursor.preproved_runtime_safe_run_op_count(), 2);
    assert_eq!(activated_tail_cursor.preproved_memory_tail_direct_safe_run_op_count(), 2);
    assert_eq!(
        cached_rom_block_preproved_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 1),
        1
    );
    assert_eq!(
        cached_rom_block_preproved_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 2),
        0
    );

    let mut second_machine = GbaMachine::new().unwrap();
    second_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    second_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
    second_machine
        .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap();

    let second_machine_prepared_entry = second_machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(second_machine_prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::None);
    assert_eq!(second_machine_prepared_entry.op_count(), 0);
    assert_eq!(
        prepared_direct_memory_payload_op_count_for_execution_block(&second_machine, 0x0800_0000, ArmExecutionMode::Thumb),
        0
    );
    let second_machine_outcome = second_machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();

    assert!(second_machine_outcome.warmed());
    assert_eq!(second_machine_outcome.direct_safe_memory_plan_run_op_count(), 2);
    assert_eq!(
        cached_rom_block_preproved_memory_tail_direct_safe_run_count(&second_machine, 0x0800_0000, ArmExecutionMode::Thumb, 0),
        2
    );
    assert_eq!(
        second_machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0000, ArmExecutionMode::Thumb)
            .direct_memory_plan(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2)
    );
    assert_eq!(
        second_machine
            .arm7tdmi_block_store
            .executable_effect_block_runs(0x0800_0002, ArmExecutionMode::Thumb)
            .direct_memory_plan(),
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(1)
    );
    let second_machine_prepared_entry = second_machine.prepared_memory_entry_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb);
    assert_eq!(second_machine_prepared_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory);
    assert_eq!(second_machine_prepared_entry.op_count(), 3);
    let second_machine_prepared_tail_entry = second_machine.prepared_memory_entry_for_execution_address(0x0800_0002, ArmExecutionMode::Thumb);
    assert_eq!(
        second_machine_prepared_tail_entry.kind(),
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
    );
    assert_eq!(second_machine_prepared_tail_entry.op_count(), 2);
    assert_eq!(
        cached_rom_block_preproved_memory_tail_direct_safe_run_count(&second_machine, 0x0800_0000, ArmExecutionMode::Thumb, 1),
        1
    );
    assert_eq!(
        second_machine
            .arm7tdmi_block_store
            .ops
            .preproved_runtime_safe_run_op_counts[0..3],
        [2, 1, 0]
    );
    second_machine
        .arm7tdmi_block_store
        .ops
        .preproved_memory_tail_direct_safe_run_op_counts[1] = 99;
    let active_tail_cursor = second_machine
        .active_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0002)
        .unwrap();
    assert_eq!(
        second_machine
            .executable_effect_block_runs_for_active_tail_cursor(active_tail_cursor)
            .direct_memory_plan()
            .map(GbaMachineArm7tdmiExecutableEffectBlockRun::op_count)
            .unwrap_or_default(),
        1
    );
}

#[test]
fn active_tail_effect_block_runs_carry_static_bulk_memory_plan_or_noop() {
    let mut rom_bytes = build_test_cartridge_rom();
    rom_bytes[0..2].copy_from_slice(&0x6800u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C49u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0000)
        .unwrap()
        .unwrap();

    assert!(
        machine
            .executable_effect_block_runs_for_active_tail_cursor(active_tail_cursor)
            .bulk_memory_plan()
            .is_noop()
    );

    let plan = build_test_bulk_fill_plan();
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        0x0800_0000,
        ArmExecutionMode::Thumb,
        plan,
    )]);

    assert_eq!(
        machine
            .executable_effect_block_runs_for_active_tail_cursor(active_tail_cursor)
            .bulk_memory_plan(),
        plan
    );
}

#[test]
fn committed_block_ops_live_in_parallel_slabs() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
        0x0200_0000,
        CachedDecodedInstruction {
            raw_opcode_bits: 0xE280_0001,
            handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::RegisterOnly,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        },
    ));
    block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
        0x0200_0004,
        CachedDecodedInstruction {
            raw_opcode_bits: 0xE281_1001,
            handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::RegisterOnly,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        },
    ));

    let handle = block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();
    let header = *block_store.headers.get(handle);

    assert_eq!(header.first_op_index, 0);
    assert_eq!(header.op_count, 2);
    assert_eq!(block_store.ops.instruction_addresses.len(), 2);
    assert_eq!(block_store.ops.raw_opcode_bits.len(), 2);
    assert_eq!(block_store.ops.handler_kinds.len(), 2);
    assert_eq!(block_store.ops.register_only_internal_wait_kinds.len(), 2);
    assert_eq!(block_store.ops.memory_plan_kinds.len(), 2);
    assert_eq!(block_store.ops.instruction_fetch_timing_plans.len(), 2);
    assert_eq!(block_store.ops.flags.len(), 2);
    assert_eq!(block_store.ops.timing_kinds.len(), 2);
    assert_eq!(block_store.ops.memory_kinds.len(), 2);
    assert_eq!(block_store.ops.arm_block_data_transfer_opcodes.len(), 2);
    assert_eq!(block_store.ops.thumb_block_data_transfer_opcodes.len(), 2);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts.len(), 2);
    assert_eq!(block_store.ops.register_only_run_op_counts.len(), 2);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts.len(), 2);
    assert_eq!(block_store.ops.preproved_runtime_safe_run_op_counts.len(), 2);
    assert_eq!(block_store.ops.instruction_addresses[0], 0x0200_0000);
    assert_eq!(block_store.ops.instruction_addresses[1], 0x0200_0004);
    assert_eq!(block_store.ops.raw_opcode_bits[0], 0xE280_0001);
    assert_eq!(block_store.ops.raw_opcode_bits[1], 0xE281_1001);
    assert_eq!(
        block_store.ops.register_only_internal_wait_kinds[0],
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
    );
    assert_eq!(
        block_store.ops.register_only_internal_wait_kinds[1],
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
    );
    assert_eq!(block_store.ops.memory_plan_kinds[0], GbaMachineArm7tdmiBlockMemoryPlanKind::None);
    assert_eq!(block_store.ops.memory_plan_kinds[1], GbaMachineArm7tdmiBlockMemoryPlanKind::None);
    assert_eq!(
        block_store.ops.instruction_fetch_timing_plans[0],
        GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::Ewram, ArmExecutionMode::Arm)
    );
    assert_eq!(
        block_store.ops.instruction_fetch_timing_plans[1],
        GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::Ewram, ArmExecutionMode::Arm)
    );
    assert_eq!(block_store.ops.register_only_run_op_counts[0], 2);
    assert_eq!(block_store.ops.register_only_run_op_counts[1], 1);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[0], 0);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[1], 0);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[0], 2);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[1], 1);
    assert_eq!(header.execution_region_proof.generation_stamp(), 1);
    assert_eq!(
        header
            .execution_region_proof
            .local_address_range()
            .start_address(),
        0
    );
    assert_eq!(header.execution_region_proof.local_address_range().byte_count(), 8);
    assert!(header.execution_region_proof.flags().direct_instruction_fetch());
    assert!(
        header
            .execution_region_proof
            .flags()
            .side_effect_free_instruction_fetch()
    );
    assert!(
        header
            .execution_region_proof
            .flags()
            .invalidated_by_work_ram_write()
    );
    assert!(!header.execution_region_proof.flags().waitstate_sensitive());
}

#[test]
fn committed_block_execution_region_proof_rejects_stale_work_ram_generation() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
        0x0200_0000,
        CachedDecodedInstruction {
            raw_opcode_bits: 0xE280_0001,
            handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::RegisterOnly,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        },
    ));
    block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
        0x0200_0004,
        CachedDecodedInstruction {
            raw_opcode_bits: 0xE281_1001,
            handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::RegisterOnly,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        },
    ));

    let handle = block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();

    let mut active_block_cursor = Default::default();
    assert!(
        block_store
            .begin_block_cursor(&mut active_block_cursor, handle)
            .is_some()
    );

    block_store.invalidate_work_ram_write(0x0200_0000, emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word);

    assert!(
        block_store
            .begin_block_cursor(&mut active_block_cursor, handle)
            .is_none()
    );
    assert!(!active_block_cursor.is_active());
}

#[test]
fn trusted_run_advance_carries_validated_active_tail_cursor() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };
    block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001));
    block_store.push_builder_op(block_op(0x0200_0004, 0xE281_1001));
    block_store.push_builder_op(block_op(0x0200_0008, 0xE282_2001));
    block_store.push_builder_op(block_op(0x0200_000C, 0xE283_3001));

    let handle = block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();

    let mut active_block_cursor = Default::default();
    assert!(
        block_store
            .begin_block_cursor(&mut active_block_cursor, handle)
            .is_some()
    );
    assert_eq!(active_block_cursor.next_op_offset, 1);
    let header = block_store.headers.get(handle);
    let active_block_tail_cursor = block_store
        .ops
        .active_block_tail_cursor(active_block_cursor, 1, active_block_cursor.next_op_offset, header)
        .unwrap();
    assert_eq!(
        active_block_tail_cursor
            .trusted_next_tail_cursor_after_op_count(0)
            .cursor()
            .unwrap()
            .instruction_address(),
        0x0200_0004
    );
    let carried_one_step_tail_cursor = active_block_tail_cursor
        .trusted_next_tail_cursor_after_one_op()
        .unwrap();
    assert_eq!(carried_one_step_tail_cursor.instruction_address(), 0x0200_0008);
    assert_eq!(
        active_block_tail_cursor
            .trusted_next_tail_cursor_after_op_count(1)
            .cursor()
            .unwrap()
            .instruction_address(),
        0x0200_0008
    );
    let carried_two_step_tail_cursor = carried_one_step_tail_cursor
        .trusted_next_tail_cursor_after_one_op()
        .unwrap();
    assert_eq!(carried_two_step_tail_cursor.instruction_address(), 0x0200_000C);
    assert_eq!(
        active_block_tail_cursor
            .trusted_next_tail_cursor_after_op_count(2)
            .cursor()
            .unwrap()
            .instruction_address(),
        0x0200_000C
    );
    assert!(
        active_block_tail_cursor
            .trusted_next_tail_cursor_after_op_count(3)
            .is_untrusted()
    );
    let mut partial_active_block_cursor = active_block_cursor;
    let partial_next_tail_cursor = block_store
        .advance_active_block_tail_cursor_after_trusted_run(&mut partial_active_block_cursor, active_block_tail_cursor, 1)
        .cursor()
        .unwrap();
    assert_eq!(partial_active_block_cursor.next_op_offset, 2);
    assert_eq!(partial_next_tail_cursor.instruction_address(), 0x0200_0008);
    assert_eq!(
        partial_next_tail_cursor
            .trusted_next_tail_cursor_after_one_op()
            .unwrap()
            .instruction_address(),
        0x0200_000C
    );
    let one_op_run = block_store
        .peek_active_block_tail_run(active_block_cursor, active_block_tail_cursor, 1)
        .unwrap();
    assert_eq!(one_op_run.op_count(), 1);
    let trusted_next_tail_cursor = one_op_run
        .trusted_next_tail_cursor_after_full_run()
        .cursor()
        .unwrap();
    assert_eq!(trusted_next_tail_cursor.instruction_address(), 0x0200_0008);
    let run = block_store
        .peek_active_block_tail_run(active_block_cursor, active_block_tail_cursor, 2)
        .unwrap();
    assert_eq!(run.op_count(), 2);
    assert_eq!(run.run_op(1).unwrap().raw_opcode_bits(), 0xE282_2001);
    assert_eq!(
        run.trusted_next_tail_cursor_after_full_run()
            .cursor()
            .unwrap()
            .instruction_address(),
        0x0200_000C
    );

    let next_tail_cursor = block_store
        .advance_active_block_tail_cursor_after_trusted_full_run(
            &mut active_block_cursor,
            active_block_tail_cursor,
            one_op_run.op_count(),
            one_op_run.trusted_next_tail_cursor_after_full_run(),
        )
        .cursor()
        .unwrap();
    assert_eq!(active_block_cursor.next_op_offset, 2);
    assert_eq!(next_tail_cursor.instruction_address(), 0x0200_0008);

    let final_tail_cursor = block_store
        .advance_active_block_tail_cursor_after_trusted_run(&mut active_block_cursor, next_tail_cursor, 1)
        .cursor()
        .unwrap();
    assert_eq!(final_tail_cursor.instruction_address(), 0x0200_000C);
    assert!(
        block_store
            .advance_active_block_tail_cursor_after_trusted_run(&mut active_block_cursor, final_tail_cursor, 1)
            .is_block_end()
    );
    assert!(!active_block_cursor.is_active());
}

#[test]
fn trusted_register_only_run_uses_carried_tail_cursor_metadata() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };
    block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001));
    block_store.push_builder_op(block_op(0x0200_0004, 0xE281_1001));
    block_store.push_builder_op(block_op(0x0200_0008, 0xE282_2001));

    let handle = block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();
    let mut active_block_cursor = Default::default();
    assert!(
        block_store
            .begin_block_cursor(&mut active_block_cursor, handle)
            .is_some()
    );
    let header = block_store.headers.get(handle);
    let active_block_tail_cursor = block_store
        .ops
        .active_block_tail_cursor(active_block_cursor, 1, active_block_cursor.next_op_offset, header)
        .unwrap();

    let trusted_run = active_block_tail_cursor.trusted_register_only_run(8).unwrap();
    assert_eq!(trusted_run.first_block_op_index(), 1);
    assert_eq!(trusted_run.op_count(), 2);
    assert_eq!(trusted_run.run_op(0).unwrap().raw_opcode_bits(), 0xE281_1001);
    assert_eq!(trusted_run.run_op(1).unwrap().raw_opcode_bits(), 0xE282_2001);
    assert!(
        trusted_run
            .trusted_next_tail_cursor_after_full_run()
            .is_block_end()
    );
    assert_eq!(trusted_run.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(trusted_run.handler_kind(), DecodedHandlerKind::ArmDataProcessingImmediate);
}

#[test]
fn trusted_full_run_advance_accepts_equivalent_cursor_with_thinner_lookahead() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };
    block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001));
    block_store.push_builder_op(block_op(0x0200_0004, 0xE281_1001));
    block_store.push_builder_op(block_op(0x0200_0008, 0xE282_2001));
    block_store.push_builder_op(block_op(0x0200_000C, 0xE283_3001));
    block_store.push_builder_op(block_op(0x0200_0010, 0xE284_4001));

    let handle = block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();
    let mut active_block_cursor = Default::default();
    assert!(
        block_store
            .begin_block_cursor(&mut active_block_cursor, handle)
            .is_some()
    );
    let header = block_store.headers.get(handle);
    let active_block_tail_cursor = block_store
        .ops
        .active_block_tail_cursor(active_block_cursor, 1, active_block_cursor.next_op_offset, header)
        .unwrap();
    let mut run = block_store
        .peek_active_block_tail_run(active_block_cursor, active_block_tail_cursor, 2)
        .unwrap();
    let mut thinned_next_tail_cursor = run.trusted_next_tail_cursor_after_full_run().cursor().unwrap();
    assert_eq!(thinned_next_tail_cursor.instruction_address(), 0x0200_000C);
    assert!(
        thinned_next_tail_cursor
            .trusted_next_tail_cursor_after_one_op()
            .is_some()
    );
    thinned_next_tail_cursor.next_tail_cursor_after_one_op = None;
    thinned_next_tail_cursor.next_tail_cursor_after_two_ops = None;
    run.next_tail_cursor_after_full_run = Some(thinned_next_tail_cursor);

    let next_tail_cursor = block_store
        .advance_active_block_tail_cursor_after_trusted_full_run(
            &mut active_block_cursor,
            active_block_tail_cursor,
            run.op_count(),
            run.trusted_next_tail_cursor_after_full_run(),
        )
        .cursor()
        .unwrap();

    assert_eq!(active_block_cursor.next_op_offset, 3);
    assert_eq!(next_tail_cursor.instruction_address(), 0x0200_000C);
}

#[test]
fn register_only_run_counts_stop_at_handler_family_changes() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits, handler_kind| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };

    block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001, DecodedHandlerKind::ArmDataProcessingImmediate));
    block_store.push_builder_op(block_op(0x0200_0004, 0xE081_1002, DecodedHandlerKind::ArmDataProcessingRegister));
    block_store.push_builder_op(block_op(0x0200_0008, 0xE082_2003, DecodedHandlerKind::ArmDataProcessingRegister));

    block_store
        .commit_builder_block(
            0x0200_0000,
            ArmExecutionMode::Arm,
            Arm7tdmiBlockLaneSelector::ArmEwram,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();

    assert_eq!(block_store.ops.register_only_run_op_counts[0], 1);
    assert_eq!(block_store.ops.register_only_run_op_counts[1], 2);
    assert_eq!(block_store.ops.register_only_run_op_counts[2], 1);
}

#[test]
fn runtime_safe_active_tail_counts_are_preclassified_per_block_op() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits, handler_kind, memory_kind| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };

    block_store.push_builder_op(block_op(
        0x0800_0000,
        0x1C00,
        DecodedHandlerKind::ThumbDataProcessing,
        DecodedMemoryKind::RegisterOnly,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0002,
        0x6800,
        DecodedHandlerKind::ThumbLoadStore,
        DecodedMemoryKind::SingleMemoryAccess,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0004,
        0x1C49,
        DecodedHandlerKind::ThumbDataProcessing,
        DecodedMemoryKind::RegisterOnly,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0006,
        0x6001,
        DecodedHandlerKind::ThumbLoadStore,
        DecodedMemoryKind::SingleMemoryAccess,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0008,
        0x1C92,
        DecodedHandlerKind::ThumbDataProcessing,
        DecodedMemoryKind::RegisterOnly,
    ));

    block_store
        .commit_builder_block(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            Arm7tdmiBlockLaneSelector::ThumbRom,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();

    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[0], 5);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[1], 4);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[2], 3);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[3], 2);
    assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[4], 1);
}

#[test]
fn direct_safe_memory_plan_run_counts_preclassify_contiguous_supported_memory_plans() {
    let mut block_store = GbaMachineArm7tdmiBlockStore::new();
    let block_op = |instruction_address, raw_opcode_bits, handler_kind, memory_kind| {
        DecodedBlockOp::from_decoded_instruction(
            instruction_address,
            CachedDecodedInstruction {
                raw_opcode_bits,
                handler_kind,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        )
    };

    block_store.push_builder_op(block_op(
        0x0800_0000,
        0x6800,
        DecodedHandlerKind::ThumbLoadStore,
        DecodedMemoryKind::SingleMemoryAccess,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0002,
        0x6001,
        DecodedHandlerKind::ThumbLoadStore,
        DecodedMemoryKind::SingleMemoryAccess,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0004,
        0x1C49,
        DecodedHandlerKind::ThumbDataProcessing,
        DecodedMemoryKind::RegisterOnly,
    ));
    block_store.push_builder_op(block_op(
        0x0800_0006,
        0xC306,
        DecodedHandlerKind::ThumbBlockDataTransfer,
        DecodedMemoryKind::BlockMemoryAccess,
    ));

    block_store
        .commit_builder_block(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            Arm7tdmiBlockLaneSelector::ThumbRom,
            0,
            1,
            Arm7tdmiBlockExitKind::ConservativeBoundary,
        )
        .unwrap();

    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[0], 2);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[1], 1);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[2], 0);
    assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[3], 1);
}

#[test]
fn register_only_internal_wait_kinds_preclassify_opcode_shapes() {
    let block_op = |raw_opcode_bits, handler_kind| DecodedBlockOp {
        raw_opcode_bits,
        handler_kind,
        flags: DecodedInstructionFlags::default(),
        timing_kind: DecodedTimingKind::Ordinary,
        memory_kind: DecodedMemoryKind::RegisterOnly,
        arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
        thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        instruction_address: 0x0800_0000,
    };

    assert_eq!(
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE1A0_1210, DecodedHandlerKind::ArmDataProcessingRegister)),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmRegisterShift
    );
    assert_eq!(
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE001_0392, DecodedHandlerKind::ArmMultiply)),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmMultiply
    );
    assert_eq!(
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0x4091, DecodedHandlerKind::ThumbRegisterOperation)),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbRegisterShift
    );
    assert_eq!(
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0x4351, DecodedHandlerKind::ThumbRegisterOperation)),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbMultiply
    );
    assert_eq!(
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE280_0001, DecodedHandlerKind::ArmDataProcessingImmediate)),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
    );
}

#[test]
fn memory_plan_kinds_preclassify_load_shapes_without_allocating_side_plans() {
    let block_op = |raw_opcode_bits, handler_kind| DecodedBlockOp {
        raw_opcode_bits,
        handler_kind,
        flags: DecodedInstructionFlags::default(),
        timing_kind: DecodedTimingKind::Ordinary,
        memory_kind: DecodedMemoryKind::SingleMemoryAccess,
        arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
        thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
        instruction_address: 0x0800_0000,
    };

    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE590_1000, DecodedHandlerKind::ArmSingleDataTransfer)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE792_1003, DecodedHandlerKind::ArmSingleDataTransfer)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE1D0_10F0, DecodedHandlerKind::ArmHalfwordSignedDataTransfer)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE195_60D7, DecodedHandlerKind::ArmHalfwordSignedDataTransfer)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x4902, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x69D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x58D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x6051, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x71D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x81D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x50D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x54D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
    assert_eq!(
        GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x52D1, DecodedHandlerKind::ThumbLoadStore)),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
}

#[test]
fn prepared_direct_memory_accepts_register_offset_load_store_shapes() {
    assert!(super::prepared_thumb_direct_memory_opcode_is_static_preparable(0x4901));
    assert!(super::prepared_thumb_direct_memory_opcode_is_static_preparable(0x58D1));
    assert!(super::prepared_thumb_direct_memory_opcode_is_static_preparable(0x50D1));
    assert!(super::prepared_thumb_direct_memory_opcode_is_static_preparable(0x5ED1));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE792_1003));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE782_1003));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE512_1004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE712_1003));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE502_1004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE702_1003));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE59F_1004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE492_1004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE5A2_3004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE6A2_1003));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE582_F004));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE195_60D7));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE1F2_13B4));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE003_40B5));
    assert!(super::prepared_arm_direct_memory_opcode_is_static_preparable(0xE1C2_F0B8));
}
