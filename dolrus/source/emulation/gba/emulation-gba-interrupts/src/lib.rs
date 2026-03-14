mod gba_interrupt_kind;
mod gba_interrupt_service;

pub use gba_interrupt_kind::GbaInterruptKind;
pub use gba_interrupt_service::{
    GBA_INTERRUPT_REQUEST_VECTOR_ADDRESS, enabled_pending_interrupts, has_enabled_pending_interrupts, request_interrupt, service_pending_interrupt_request,
    should_service_pending_interrupt_request,
};
