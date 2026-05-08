use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiArmSingleDataTransferOffset,
    Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbLoadStoreOpcode,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};
use emulation_arm_interpreter::{evaluate_arm_shifted_register_operand, should_execute_arm_opcode};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_block_transfer_address::checked_thumb_block_transfer_word_address;
use super::arm7tdmi_direct_safe_memory_operation::{
    direct_safe_arm_indexed_transfer_address, thumb_load_store_operation_access_width, thumb_load_store_operation_is_direct_safe_load,
    thumb_load_store_operation_is_direct_safe_store,
};
use super::arm7tdmi_direct_safe_memory_plan_miss::{
    GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, classify_direct_safe_load_plan_surface_miss_reason,
    classify_direct_safe_store_plan_surface_miss_reason, direct_safe_memory_plan_missing_effect_kind,
};
use super::arm7tdmi_instruction_addressing::instruction_address_for_execution;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason;

impl GbaMachine {
    pub(in crate::gba_machine) fn record_direct_safe_memory_plan_missing_diagnostic(
        &mut self,
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        diagnostic: GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic,
    ) {
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_reason(diagnostic.reason);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_address_region(diagnostic.address);
        let effect_kind = direct_safe_memory_plan_missing_effect_kind(memory_plan_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_io_halfword_address_effect_kind(diagnostic.address, effect_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_store_fence_class(diagnostic.address, effect_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_access_width(diagnostic.access_width);
    }

    pub(in crate::gba_machine) fn direct_safe_arm_single_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(raw_opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ConditionFailed,
                None,
                None,
            ));
        }

        match decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits) {
            Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                access_width,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_single_data_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && base_register_index == destination_register_index)
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                access_width,
                add_offset,
                pre_index,
                offset,
                ..
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_single_data_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            None => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                None,
            )),
        }
    }

    pub(in crate::gba_machine) fn direct_safe_arm_halfword_signed_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(raw_opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ConditionFailed,
                None,
                None,
            ));
        }

        match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits) {
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Halfword;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Byte;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Halfword;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
                base_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
                ..
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if writeback && base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, transfer_address, Arm7tdmiMemoryAccessWidth::Halfword)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(Arm7tdmiMemoryAccessWidth::Halfword),
                ))
            }
            None => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                None,
            )),
        }
    }

    fn direct_safe_arm_single_data_transfer_address(
        &self,
        base_address: u32,
        add_offset: bool,
        pre_index: bool,
        offset: Arm7tdmiArmSingleDataTransferOffset,
    ) -> Result<u32, DolrusError> {
        let offset_value = match offset {
            Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => {
                evaluate_arm_shifted_register_operand(&self.arm7tdmi_register_file, offset_operand_spec)?.value
            }
        };
        let indexed_address = direct_safe_arm_indexed_transfer_address(base_address, offset_value, add_offset);
        Ok(if pre_index { indexed_address } else { base_address })
    }

    fn direct_safe_arm_halfword_signed_transfer_address(
        &self,
        base_address: u32,
        add_offset: bool,
        pre_index: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    ) -> Result<u32, DolrusError> {
        let offset_value = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => self
                .arm7tdmi_register_file
                .read_register(offset_register_index)?,
        };
        let indexed_address = direct_safe_arm_indexed_transfer_address(base_address, offset_value, add_offset);
        Ok(if pre_index { indexed_address } else { base_address })
    }

    pub(in crate::gba_machine) fn direct_safe_thumb_load_store_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
        if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16;
        match active_block_tail_cursor.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                };
                let program_counter_value = self
                    .arm7tdmi_register_file
                    .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
                let load_address = (program_counter_value & 0xFFFF_FFFC).wrapping_add(immediate_offset);
                let reason = self.direct_safe_load_plan_surface_miss_reason(load_address, Arm7tdmiMemoryAccessWidth::Word)?;
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    immediate_offset,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let load_address = base_address.wrapping_add(immediate_offset);
                let reason = if !thumb_load_store_operation_is_direct_safe_load(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, load_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let offset_value = self
                    .arm7tdmi_register_file
                    .read_register(offset_register_index)?;
                let load_address = base_address.wrapping_add(offset_value);
                let reason = if !thumb_load_store_operation_is_direct_safe_load(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, load_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    immediate_offset,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let store_address = base_address.wrapping_add(immediate_offset);
                let reason = if !thumb_load_store_operation_is_direct_safe_store(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, store_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(store_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let offset_value = self
                    .arm7tdmi_register_file
                    .read_register(offset_register_index)?;
                let store_address = base_address.wrapping_add(offset_value);
                let reason = if !thumb_load_store_operation_is_direct_safe_store(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, store_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(store_address),
                    Some(access_width),
                ))
            }
            _ => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
                None,
                None,
            )),
        }
    }

    pub(in crate::gba_machine) fn direct_safe_thumb_block_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                Some(Arm7tdmiMemoryAccessWidth::Word),
            ));
        };

        match decoded_block_data_transfer_opcode.opcode() {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self
                    .arm7tdmi_register_file
                    .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
                if register_list == 0
                    || decoded_block_data_transfer_opcode.loads_program_counter()
                    || decoded_block_data_transfer_opcode.load_skips_base_writeback()
                {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    false,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: false,
                pre_index: true,
            } => {
                let base_address = self
                    .arm7tdmi_register_file
                    .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
                if register_list == 0 {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    true,
                    base_address.wrapping_sub(decoded_block_data_transfer_opcode.transferred_bytes()),
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                if register_list == 0
                    || decoded_block_data_transfer_opcode.loads_program_counter()
                    || decoded_block_data_transfer_opcode.load_skips_base_writeback()
                {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    false,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                if register_list == 0 {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    true,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            _ => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                None,
                Some(Arm7tdmiMemoryAccessWidth::Word),
            )),
        }
    }

    fn direct_safe_thumb_block_transfer_surface_miss_diagnostic(
        &self,
        store: bool,
        start_address: u32,
        transfer_word_count: u8,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
                    None,
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ));
            };
            let reason = self.direct_safe_load_store_miss_reason(store, transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
            if reason != GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown {
                return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ));
            }
        }

        Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
            Some(start_address),
            Some(Arm7tdmiMemoryAccessWidth::Word),
        ))
    }

    fn direct_safe_load_store_miss_reason(
        &self,
        store: bool,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, DolrusError> {
        if address != access_width.aligned_address(address) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnalignedAddress);
        }

        if store {
            if self
                .prove_direct_safe_store_region(address, access_width)?
                .is_some()
            {
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown)
            } else {
                Ok(classify_direct_safe_store_plan_surface_miss_reason(address))
            }
        } else {
            self.direct_safe_load_plan_surface_miss_reason(address, access_width)
        }
    }

    fn direct_safe_load_plan_surface_miss_reason(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, DolrusError> {
        if self
            .prove_direct_safe_load_region(address, access_width)?
            .is_some()
        {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown);
        }

        Ok(classify_direct_safe_load_plan_surface_miss_reason(address, access_width))
    }
}
