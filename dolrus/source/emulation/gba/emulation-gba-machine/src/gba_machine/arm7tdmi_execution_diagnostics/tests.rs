use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

pub(super) use super::{
    ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT, ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT, ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT,
    ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT, ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT, GbaMachineArm7tdmiExecutionDiagnostics,
    GbaMachineArm7tdmiMachineWorkRamWriteContext, GbaMachineArm7tdmiRecentControlTransfer, GbaMachineArm7tdmiRecentControlTransferHistory,
    GbaMachineArm7tdmiRecentDataLoadHistory, GbaMachineArm7tdmiRecentDataStoreHistory, GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory,
    GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory, GbaMachineArm7tdmiRecentProgramStatusRegisterHistory, GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    GbaMachineArm7tdmiTrackedDataLoadHistory, GbaMachineArm7tdmiTrackedWorkRamWriteHistory, format_arm7tdmi_register_snapshot,
};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;
use crate::{GbaMachine, GbaMachineRecentHleSoftwareInterruptEntry};

mod history_report_tests;
mod register_snapshot_tests;
mod stack_base_value_source_tests;
mod stack_producer_write_provenance_tests;
mod stack_window_callback_surface_tests;
mod work_ram_history_tests;

#[test]
fn disabled_memory_diagnostics_view_does_not_record_memory_history() {
    let mut execution_diagnostics = GbaMachineArm7tdmiExecutionDiagnostics::new();
    execution_diagnostics.set_enabled(false);

    {
        let mut memory_view = execution_diagnostics.memory_view();
        memory_view.record_data_load(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0000,
            0x1234_5678,
        );
        memory_view.record_data_store(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0004,
            0x89AB_CDEF,
        );
        memory_view.record_work_ram_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0008,
            0xCAFE_BABE,
        );
    }

    assert!(
        execution_diagnostics
            .recent_data_load_history
            .entries
            .is_empty()
    );
    assert!(
        execution_diagnostics
            .recent_data_store_history
            .entries
            .is_empty()
    );
    assert!(
        execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0008)
            .is_none()
    );
}
