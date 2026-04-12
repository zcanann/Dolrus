use std::collections::VecDeque;

use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ArmExecutionMode};
use emulation_gba_dma::GbaDmaChannelId;

use super::{
    ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT, ARM7TDMI_RETAINED_STACK_BASE_SOURCE_REGION_WRITE_HISTORY_LIMIT,
    ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT, GbaMachineArm7tdmiRecentControlTransferHistory, GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind,
    GbaMachineArm7tdmiRecentGeneralRegisterWrite, canonical_work_ram_address, format_recent_work_ram_write, format_work_ram_endpoint_address,
};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiWorkRamRegion {
    Ewram,
    Iwram,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDmaWorkRamWriteContext {
    pub(super) channel_id: GbaDmaChannelId,
    pub(super) remaining_transfer_unit_count: u32,
    pub(super) source_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiMachineWorkRamWriteContext {
    NoBiosIrqAcknowledgeFlagsUpdate,
    NoBiosIrqScratchWordsClear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiTrackedWorkRamWriteRetentionWindow {
    pub(super) evicted_entry_count: u64,
    pub(super) oldest_retained_instruction_sequence_number: Option<u64>,
    pub(super) newest_retained_instruction_sequence_number: Option<u64>,
    pub(super) unsequenced_retained_write_count: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRecentWorkRamWrite {
    pub(super) dma_transfer_context: Option<GbaMachineArm7tdmiDmaWorkRamWriteContext>,
    pub(super) machine_write_context: Option<GbaMachineArm7tdmiMachineWorkRamWriteContext>,
    pub(super) instruction_sequence_number: Option<u64>,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) instruction_address: u32,
    pub(super) software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
    pub(super) instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
    pub(super) instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
    pub(super) access_width: Arm7tdmiMemoryAccessWidth,
    pub(super) bus_address: u32,
    pub(super) canonical_address: u32,
    pub(super) region: GbaMachineArm7tdmiWorkRamRegion,
    pub(super) value: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRetainedWorkRamSourceRegionWrites {
    pub(super) instruction_sequence_number: u64,
    pub(super) first_canonical_address: u32,
    pub(super) byte_count: u32,
    pub(super) writes_before_load: Vec<GbaMachineArm7tdmiRecentWorkRamWrite>,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentWorkRamWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentWorkRamWrite>,
}

impl GbaMachineArm7tdmiRecentWorkRamWriteHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            None,
            execution_mode,
            instruction_address,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(super) fn record_write_with_instruction_snapshot(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            instruction_sequence_number,
            None,
            None,
            execution_mode,
            instruction_address,
            None,
            Some(*instruction_general_register_values),
            Some(*instruction_general_register_value_sources),
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_hle_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            None,
            execution_mode,
            instruction_address,
            Some(software_interrupt),
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_machine_write(
        &mut self,
        machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            Some(machine_write_context),
            ArmExecutionMode::Arm,
            0,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    fn record_write_with_context(
        &mut self,
        instruction_sequence_number: Option<u64>,
        dma_transfer_context: Option<GbaMachineArm7tdmiDmaWorkRamWriteContext>,
        machine_write_context: Option<GbaMachineArm7tdmiMachineWorkRamWriteContext>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
        instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
            return;
        };

        if self.entries.len() == ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentWorkRamWrite {
            dma_transfer_context,
            machine_write_context,
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            software_interrupt,
            instruction_general_register_values,
            instruction_general_register_value_sources,
            access_width,
            bus_address,
            canonical_address,
            region,
            value,
        });
    }

    pub(crate) fn record_dma_write(
        &mut self,
        instruction_sequence_number: u64,
        channel_id: GbaDmaChannelId,
        source_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
        remaining_transfer_unit_count: u32,
    ) {
        self.record_write_with_context(
            Some(instruction_sequence_number),
            Some(GbaMachineArm7tdmiDmaWorkRamWriteContext {
                channel_id,
                remaining_transfer_unit_count,
                source_address,
            }),
            None,
            ArmExecutionMode::Arm,
            source_address,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(super) fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent work RAM writes: none".to_owned();
        }

        let mut formatted_history = String::from("recent work RAM writes:");
        for work_ram_write in &self.entries {
            formatted_history.push_str(&format!("\n  {}", format_recent_work_ram_write(work_ram_write)));
        }

        formatted_history
    }
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiTrackedWorkRamWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentWorkRamWrite>,
    max_entry_count: usize,
    evicted_entry_count: u64,
}

impl GbaMachineArm7tdmiTrackedWorkRamWriteHistory {
    pub(crate) fn new() -> Self {
        Self::new_with_limit(ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT)
    }

    pub(crate) fn new_with_limit(max_entry_count: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_entry_count),
            max_entry_count,
            evicted_entry_count: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.evicted_entry_count = 0;
    }

    pub(crate) fn record_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            None,
            execution_mode,
            instruction_address,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(super) fn record_write_with_instruction_snapshot(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            instruction_sequence_number,
            None,
            None,
            execution_mode,
            instruction_address,
            None,
            Some(*instruction_general_register_values),
            Some(*instruction_general_register_value_sources),
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_hle_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            None,
            execution_mode,
            instruction_address,
            Some(software_interrupt),
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_machine_write(
        &mut self,
        machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            None,
            Some(machine_write_context),
            ArmExecutionMode::Arm,
            0,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    fn record_write_with_context(
        &mut self,
        instruction_sequence_number: Option<u64>,
        dma_transfer_context: Option<GbaMachineArm7tdmiDmaWorkRamWriteContext>,
        machine_write_context: Option<GbaMachineArm7tdmiMachineWorkRamWriteContext>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
        instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
            return;
        };
        let recorded_write = GbaMachineArm7tdmiRecentWorkRamWrite {
            dma_transfer_context,
            machine_write_context,
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            software_interrupt,
            instruction_general_register_values,
            instruction_general_register_value_sources,
            access_width,
            bus_address,
            canonical_address,
            region,
            value,
        };

        if self.entries.len() == self.max_entry_count {
            self.entries.pop_front();
            self.evicted_entry_count = self.evicted_entry_count.saturating_add(1);
        }

        self.entries.push_back(recorded_write);
    }

    pub(crate) fn record_dma_write(
        &mut self,
        instruction_sequence_number: u64,
        channel_id: GbaDmaChannelId,
        source_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
        remaining_transfer_unit_count: u32,
    ) {
        self.record_write_with_context(
            Some(instruction_sequence_number),
            Some(GbaMachineArm7tdmiDmaWorkRamWriteContext {
                channel_id,
                remaining_transfer_unit_count,
                source_address,
            }),
            None,
            ArmExecutionMode::Arm,
            source_address,
            None,
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    pub(super) fn format_for_recent_control_transfer_addresses(
        &self,
        recent_control_transfer_history: &GbaMachineArm7tdmiRecentControlTransferHistory,
    ) -> String {
        let recent_work_ram_endpoints = recent_control_transfer_history.recent_unique_work_ram_endpoints();
        if recent_work_ram_endpoints.is_empty() {
            return "tracked work RAM writes for recent control transfer addresses: none".to_owned();
        }

        let mut formatted_history = String::from("tracked work RAM writes for recent control transfer addresses:");
        for work_ram_endpoint in recent_work_ram_endpoints {
            let endpoint_kind_label = match work_ram_endpoint.kind {
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Source => "source",
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Target => "target",
            };
            let endpoint_address = format_work_ram_endpoint_address(work_ram_endpoint.bus_address);
            formatted_history.push_str(&format!(
                "\n  {endpoint_kind_label} {:?} {endpoint_address}: ",
                work_ram_endpoint.execution_mode
            ));
            if let Some(last_write) = self.latest_write_for_canonical_address(work_ram_endpoint.canonical_address) {
                formatted_history.push_str(&format_recent_work_ram_write(last_write));
            } else {
                formatted_history.push_str("none");
            }
        }

        formatted_history
    }

    pub(super) fn latest_writes_for_canonical_addresses(
        &self,
        canonical_addresses: &[u32],
    ) -> Vec<(u32, GbaMachineArm7tdmiRecentWorkRamWrite)> {
        canonical_addresses
            .iter()
            .filter_map(|canonical_address| {
                self.latest_write_for_canonical_address(*canonical_address)
                    .copied()
                    .map(|last_write| (*canonical_address, last_write))
            })
            .collect()
    }

    pub(super) fn latest_writes_grouped_by_instruction_for_canonical_addresses(
        &self,
        canonical_addresses: &[u32],
    ) -> Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)> {
        self.group_latest_writes_by_instruction(
            self.latest_writes_for_canonical_addresses(canonical_addresses)
                .into_iter(),
        )
    }

    fn group_latest_writes_by_instruction(
        &self,
        latest_writes: impl IntoIterator<Item = (u32, GbaMachineArm7tdmiRecentWorkRamWrite)>,
    ) -> Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)> {
        let mut grouped_writes: Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)> = Vec::new();

        for (canonical_address, last_write) in latest_writes {
            if let Some((_, grouped_addresses)) = grouped_writes
                .iter_mut()
                .find(|(grouped_write, _)| same_work_ram_write_producer_context(grouped_write, &last_write))
            {
                grouped_addresses.push(canonical_address);
            } else {
                grouped_writes.push((last_write, vec![canonical_address]));
            }
        }

        grouped_writes
    }

    pub(super) fn latest_write_for_canonical_address(
        &self,
        canonical_address: u32,
    ) -> Option<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.canonical_address == canonical_address)
    }

    pub(super) fn latest_write_for_canonical_address_before_instruction_sequence_number(
        &self,
        canonical_address: u32,
        instruction_sequence_number: u64,
    ) -> Option<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries.iter().rev().find(|entry| {
            entry.canonical_address == canonical_address
                && entry
                    .instruction_sequence_number
                    .is_some_and(|entry_sequence_number| entry_sequence_number < instruction_sequence_number)
        })
    }

    pub(super) fn latest_writes_touching_canonical_address_range_before_instruction_sequence_number(
        &self,
        first_canonical_address: u32,
        byte_count: u32,
        instruction_sequence_number: u64,
        limit: usize,
    ) -> Vec<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries
            .iter()
            .rev()
            .filter(|entry| {
                entry
                    .instruction_sequence_number
                    .is_some_and(|entry_sequence_number| entry_sequence_number < instruction_sequence_number)
                    && work_ram_write_touches_canonical_address_range(entry, first_canonical_address, byte_count)
            })
            .take(limit)
            .collect()
    }

    pub(super) fn earliest_writes_touching_canonical_address_range_from_instruction_sequence_number(
        &self,
        first_canonical_address: u32,
        byte_count: u32,
        instruction_sequence_number: u64,
        limit: usize,
    ) -> Vec<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries
            .iter()
            .filter(|entry| {
                entry
                    .instruction_sequence_number
                    .is_some_and(|entry_sequence_number| entry_sequence_number >= instruction_sequence_number)
                    && work_ram_write_touches_canonical_address_range(entry, first_canonical_address, byte_count)
            })
            .take(limit)
            .collect()
    }

    pub(super) fn retention_window(&self) -> GbaMachineArm7tdmiTrackedWorkRamWriteRetentionWindow {
        GbaMachineArm7tdmiTrackedWorkRamWriteRetentionWindow {
            evicted_entry_count: self.evicted_entry_count,
            oldest_retained_instruction_sequence_number: self
                .entries
                .iter()
                .find_map(|entry| entry.instruction_sequence_number),
            newest_retained_instruction_sequence_number: self
                .entries
                .iter()
                .rev()
                .find_map(|entry| entry.instruction_sequence_number),
            unsequenced_retained_write_count: self
                .entries
                .iter()
                .filter(|entry| entry.instruction_sequence_number.is_none())
                .count(),
        }
    }
}

#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiRetainedWorkRamSourceRegionWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRetainedWorkRamSourceRegionWrites>,
}

impl GbaMachineArm7tdmiRetainedWorkRamSourceRegionWriteHistory {
    pub(super) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RETAINED_STACK_BASE_SOURCE_REGION_WRITE_HISTORY_LIMIT),
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(super) fn retain_writes_before_load(
        &mut self,
        instruction_sequence_number: u64,
        first_canonical_address: u32,
        byte_count: u32,
        writes_before_load: Vec<GbaMachineArm7tdmiRecentWorkRamWrite>,
    ) {
        if self.entries.len() == ARM7TDMI_RETAINED_STACK_BASE_SOURCE_REGION_WRITE_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries
            .push_back(GbaMachineArm7tdmiRetainedWorkRamSourceRegionWrites {
                instruction_sequence_number,
                first_canonical_address,
                byte_count,
                writes_before_load,
            });
    }

    pub(super) fn writes_before_load_for_region(
        &self,
        instruction_sequence_number: u64,
        first_canonical_address: u32,
        byte_count: u32,
    ) -> Option<&[GbaMachineArm7tdmiRecentWorkRamWrite]> {
        self.entries
            .iter()
            .rev()
            .find(|entry| {
                entry.instruction_sequence_number == instruction_sequence_number
                    && entry.first_canonical_address == first_canonical_address
                    && entry.byte_count == byte_count
            })
            .map(|entry| entry.writes_before_load.as_slice())
    }
}

fn work_ram_write_touches_canonical_address_range(
    work_ram_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
    first_canonical_address: u32,
    byte_count: u32,
) -> bool {
    let write_start_address = work_ram_write
        .access_width
        .aligned_address(work_ram_write.canonical_address);
    let write_end_address = write_start_address.saturating_add(work_ram_write.access_width.byte_count().saturating_sub(1));
    let range_end_address = first_canonical_address.saturating_add(byte_count.saturating_sub(1));

    write_start_address <= range_end_address && first_canonical_address <= write_end_address
}

fn same_work_ram_write_producer_context(
    left_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
    right_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
) -> bool {
    if let (Some(left_context), Some(right_context)) = (left_write.dma_transfer_context, right_write.dma_transfer_context) {
        return left_context.channel_id == right_context.channel_id && left_context.source_address == right_context.source_address;
    }

    if let (Some(left_context), Some(right_context)) = (left_write.machine_write_context, right_write.machine_write_context) {
        return left_context == right_context;
    }

    left_write.dma_transfer_context.is_none()
        && right_write.dma_transfer_context.is_none()
        && left_write.machine_write_context.is_none()
        && right_write.machine_write_context.is_none()
        && left_write.execution_mode == right_write.execution_mode
        && left_write.instruction_address == right_write.instruction_address
        && left_write.software_interrupt == right_write.software_interrupt
}
