use super::*;

fn record_generic_runtime_flush_without_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}

pub(super) fn record_generic_runtime_flush_without_proof_diagnostics(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    instruction_address: u32,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
) {
    record_generic_runtime_flush_without_proof_handler(machine, decoded_handler_kind);
    if decoded_handler_kind == Some(DecodedHandlerKind::ThumbBlockDataTransfer) {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(instruction_address);
    }
    if let Some(thumb_load_store_runtime_flush_diagnostic) = thumb_load_store_runtime_flush_diagnostic {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
                thumb_load_store_runtime_flush_diagnostic.raw_opcode_bits,
                thumb_load_store_runtime_flush_diagnostic.address,
                thumb_load_store_runtime_flush_diagnostic.access_width,
                thumb_load_store_runtime_flush_diagnostic.stored_value,
                thumb_load_store_runtime_flush_diagnostic.dma_pending,
            );
    }
}

pub(super) fn record_generic_runtime_flush_after_post_instruction_dma_diagnostics(
    machine: &mut GbaMachine,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
) {
    if let Some(thumb_load_store_runtime_flush_diagnostic) = thumb_load_store_runtime_flush_diagnostic {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_diagnostic(
                thumb_load_store_runtime_flush_diagnostic.address,
                thumb_load_store_runtime_flush_diagnostic.access_width,
                thumb_load_store_runtime_flush_diagnostic.stored_value,
                thumb_load_store_runtime_flush_diagnostic.dma_pending,
            );
    }
}

pub(super) fn record_generic_runtime_flush_performance(
    machine: &mut GbaMachine,
    had_proven_quiet_window: bool,
    rejected_proof_reason: GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
    rejected_proof_source: Option<GbaMachineArm7tdmiRejectedProofRuntimeFlushSource>,
    rejected_proof_handler_kind: Option<DecodedHandlerKind>,
) {
    machine
        .arm7tdmi_performance_counters
        .record_generic_runtime_flush();
    if had_proven_quiet_window {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof();
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_reason(rejected_proof_reason);
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_source(
                rejected_proof_source.unwrap_or(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::Unknown),
            );
        record_generic_runtime_flush_after_rejected_proof_handler(machine, rejected_proof_handler_kind);
    } else {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof();
    }
}

fn record_generic_runtime_flush_after_rejected_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}
