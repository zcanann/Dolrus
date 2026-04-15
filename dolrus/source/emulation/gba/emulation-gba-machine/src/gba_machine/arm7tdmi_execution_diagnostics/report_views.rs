use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;
use super::{
    ARM7TDMI_CURRENT_STACK_HALFWORD_WINDOW_WORD_SLOT_COUNT, ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT, ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
    ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT, GbaMachineArm7tdmiRecentControlTransfer, GbaMachineArm7tdmiRecentDataLoad,
    GbaMachineArm7tdmiRecentWorkRamWrite, current_instruction_address_for_diagnostics, format_arm7tdmi_register_snapshot, format_instruction_context,
    format_recent_general_register_write, format_work_ram_address_list, indent_multiline_text, surrounding_instruction_window_addresses,
    surrounding_word_window_addresses,
};

impl GbaMachine {
    pub(crate) fn format_arm7tdmi_register_snapshot_report(&self) -> String {
        format_arm7tdmi_register_snapshot(&self.arm7tdmi_register_file)
    }

    pub(crate) fn format_arm7tdmi_recent_data_load_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_data_load_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_data_store_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_data_store_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_general_register_write_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_general_register_write_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_control_transfer_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_control_transfer_history
            .format_for_error()
    }

    #[cfg(test)]
    pub(crate) fn format_arm7tdmi_register_value_sources_report(
        &self,
        label: &str,
        register_indices: &[usize],
    ) -> String {
        self.format_arm7tdmi_current_register_value_sources(label, register_indices)
    }

    pub(super) fn format_arm7tdmi_link_register_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("link-register word window", 14)
    }

    pub(super) fn format_arm7tdmi_stack_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("stack word window", 13)
    }

    pub(super) fn format_arm7tdmi_current_stack_base_register_value_sources(&self) -> String {
        self.format_arm7tdmi_current_register_value_sources("current stack-base register value sources", &[11, 12, 13])
    }

    pub(super) fn format_arm7tdmi_recent_misaligned_stack_base_register_writes(&self) -> String {
        const STACK_BASE_REGISTER_INDICES: [usize; 2] = [11, 13];

        let mut formatted_history = String::from("retained misaligned stack-base register writes:");
        let mut current_misaligned_registers = Vec::new();
        for register_index in STACK_BASE_REGISTER_INDICES {
            let Ok(register_value) = self.arm7tdmi_register_file.read_register(register_index) else {
                continue;
            };
            if register_value & 0b11 == 0 {
                continue;
            }

            current_misaligned_registers.push(format!("r{register_index}=0x{register_value:08X}"));
        }

        if current_misaligned_registers.is_empty() {
            formatted_history.push_str("\n  current registers: none");
        } else {
            formatted_history.push_str("\n  current registers: ");
            formatted_history.push_str(&current_misaligned_registers.join(", "));
        }

        let alignment_transitions = self
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .retained_stack_base_alignment_transition_writes()
            .rev()
            .collect::<Vec<_>>();
        if alignment_transitions.is_empty() {
            formatted_history.push_str("\n  retained alignment transitions: none");
        } else {
            formatted_history.push_str("\n  retained alignment transitions:");
            for tracked_write in alignment_transitions {
                formatted_history.push_str(&format!("\n    {}", format_recent_general_register_write(&tracked_write.register_write)));
                if let Some(write_provenance) = self.format_arm7tdmi_tracked_register_write_provenance_with_depth(tracked_write, 1) {
                    formatted_history.push('\n');
                    formatted_history.push_str(&indent_multiline_text(&write_provenance, "      "));
                }
            }
        }

        let misaligned_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .retained_misaligned_stack_base_register_writes()
            .rev()
            .collect::<Vec<_>>();
        if misaligned_writes.is_empty() {
            formatted_history.push_str("\n  none");
            return formatted_history;
        }

        for tracked_write in misaligned_writes {
            formatted_history.push_str(&format!("\n  {}", format_recent_general_register_write(&tracked_write.register_write)));
            if let Some(write_provenance) = self.format_arm7tdmi_tracked_register_write_provenance_with_depth(tracked_write, 1) {
                formatted_history.push('\n');
                formatted_history.push_str(&indent_multiline_text(&write_provenance, "    "));
            }
        }

        formatted_history
    }

    fn format_arm7tdmi_current_register_value_sources(
        &self,
        label: &str,
        register_indices: &[usize],
    ) -> String {
        let mut formatted_sources = format!("{label}:");
        for &register_index in register_indices {
            match self.arm7tdmi_register_file.read_register(register_index) {
                Ok(register_value) => {
                    formatted_sources.push_str(&format!("\n  r{register_index}=0x{register_value:08X}"));
                    formatted_sources.push('\n');
                    formatted_sources.push_str(&indent_multiline_text(
                        &self.format_arm7tdmi_register_value_source(
                            self.arm7tdmi_execution_diagnostics
                                .latest_general_register_value_sources[register_index],
                            0,
                        ),
                        "    ",
                    ));
                }
                Err(error) => {
                    formatted_sources.push_str(&format!("\n  r{register_index}=<unavailable:{}>", error.message()));
                }
            }
        }

        formatted_sources
    }

    pub(super) fn arm7tdmi_current_stack_halfword_window_addresses(&self) -> Option<Vec<u32>> {
        let stack_pointer = self.arm7tdmi_register_file.read_register(13).ok()?;
        Some(
            surrounding_word_window_addresses(stack_pointer, ARM7TDMI_CURRENT_STACK_HALFWORD_WINDOW_WORD_SLOT_COUNT)
                .into_iter()
                .flat_map(|word_address| [word_address, word_address.wrapping_add(2)])
                .collect(),
        )
    }

    fn format_arm7tdmi_word_window(
        &self,
        label: &str,
        register_index: usize,
    ) -> String {
        let center_address = match self.arm7tdmi_register_file.read_register(register_index) {
            Ok(center_address) => center_address,
            Err(error) => return format!("{label}: unavailable ({})", error.message()),
        };
        let mut formatted_window = format!("{label} (current=0x{center_address:08X}):");
        for slot_address in surrounding_word_window_addresses(center_address, ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT) {
            let aligned_center_address = center_address & !0b11;
            let slot_prefix = if slot_address == aligned_center_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_word(slot_address) {
                Some(word_value) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{word_value:08X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    pub(crate) fn format_arm7tdmi_current_fetch_window(&self) -> String {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = match current_instruction_address_for_diagnostics(&self.arm7tdmi_register_file, execution_mode) {
            Some(instruction_address) => instruction_address,
            None => return "current fetch window: unavailable".to_owned(),
        };

        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let half_window_slot_count = (ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT / 2) as u32;
        let first_window_address = instruction_address.wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));

        let mut formatted_fetch_window = format!("current fetch window ({execution_mode:?}, current=0x{instruction_address:08X}):");
        for slot_index in 0..ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes));
            let slot_prefix = if slot_address == instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, execution_mode) {
                Some(opcode_bits) => {
                    let opcode_width_hex_digits = match execution_mode {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    };
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap_or_default();
        formatted_fetch_window.push_str(&format!(" (pc-register=0x{program_counter_value:08X})"));

        formatted_fetch_window
    }

    pub(crate) fn format_arm7tdmi_recent_control_transfer_target_windows(&self) -> String {
        let recent_target_windows = self
            .arm7tdmi_execution_diagnostics
            .recent_control_transfer_history
            .recent_unique_target_transfers();
        if recent_target_windows.is_empty() {
            return "recent control transfer target windows: none".to_owned();
        }

        let mut formatted_target_windows = String::from("recent control transfer target windows:");
        for control_transfer in recent_target_windows {
            formatted_target_windows.push('\n');
            formatted_target_windows.push_str(&self.format_arm7tdmi_control_transfer_target_window(&control_transfer));
        }

        formatted_target_windows
    }

    fn format_arm7tdmi_control_transfer_target_window(
        &self,
        control_transfer: &GbaMachineArm7tdmiRecentControlTransfer,
    ) -> String {
        let instruction_width_bytes = control_transfer.target_execution_mode.instruction_width_bytes();
        let half_window_slot_count = (ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT / 2) as u32;
        let first_window_address = control_transfer
            .target_instruction_address
            .wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));
        let opcode_width_hex_digits = match control_transfer.target_execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {:?} target from {:?} 0x{:08X} (current=0x{:08X}):",
            control_transfer.target_execution_mode,
            control_transfer.source_execution_mode,
            control_transfer.source_instruction_address,
            control_transfer.target_instruction_address,
        );
        for slot_index in 0..ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes));
            let slot_prefix = if slot_address == control_transfer.target_instruction_address {
                "=>"
            } else {
                "  "
            };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, control_transfer.target_execution_mode) {
                Some(opcode_bits) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    pub(super) fn format_arm7tdmi_work_ram_write_producer_instruction_window(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let instruction_window_addresses = surrounding_instruction_window_addresses(
            tracked_write.execution_mode,
            tracked_write.instruction_address,
            ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
        );
        let opcode_width_hex_digits = match tracked_write.execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {} producer for {address_list} (current=0x{:08X}):",
            format_instruction_context(
                tracked_write.execution_mode,
                tracked_write.instruction_address,
                tracked_write.software_interrupt
            ),
            tracked_write.instruction_address,
        );
        for slot_address in instruction_window_addresses {
            let slot_prefix = if slot_address == tracked_write.instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, tracked_write.execution_mode) {
                Some(opcode_bits) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    pub(super) fn format_arm7tdmi_data_load_consumer_instruction_window(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let instruction_window_addresses = surrounding_instruction_window_addresses(
            tracked_load.execution_mode,
            tracked_load.instruction_address,
            ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
        );
        let opcode_width_hex_digits = match tracked_load.execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {} consumer for {address_list} (current=0x{:08X}):",
            format_instruction_context(tracked_load.execution_mode, tracked_load.instruction_address, None),
            tracked_load.instruction_address,
        );
        for slot_address in instruction_window_addresses {
            let slot_prefix = if slot_address == tracked_load.instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, tracked_load.execution_mode) {
                Some(opcode_bits) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }
}
