use common_types::ScratchVec;
use emulation_gba_io::{
    GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM1CNT_LO_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaTimerController, GbaTimerId, GbaTimerStepChunk};

#[test]
fn stores_reload_separately_until_the_timer_is_enabled() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0x1234);

    assert_eq!(timer_controller.reload_value(GbaTimerId::Timer0), 0x1234);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );

    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0x1234
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET))
            .unwrap(),
        0x0080
    );
}

#[test]
fn masks_timer_control_bits_when_written_through_the_controller() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET))
            .unwrap(),
        0x00C7
    );
}

#[test]
fn timer_mmio_writes_route_reload_and_control_through_the_timer_controller() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, 0x1234)
        .unwrap();

    assert_eq!(timer_controller.reload_value(GbaTimerId::Timer0), 0x1234);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0x1234
    );

    timer_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0x1234
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET))
            .unwrap(),
        0x00C7
    );
}

#[test]
fn reload_mmio_writes_do_not_clobber_the_visible_counter_while_the_timer_is_running() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, 0xFFF0)
        .unwrap();
    timer_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, 0x0080)
        .unwrap();
    step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    timer_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, 0x1234)
        .unwrap();

    assert_eq!(timer_controller.reload_value(GbaTimerId::Timer0), 0x1234);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFF1
    );
}

#[test]
fn steps_direct_timers_at_the_selected_prescaler_and_raises_timer_irqs_on_overflow() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFE);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x00C0)
        .unwrap();

    let (first_step_outcome, first_step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFFF
    );
    assert_eq!(first_step_outcome.overflow_count(GbaTimerId::Timer0), 0);
    assert_eq!(
        first_overflow_post_event_cycle_count(first_step_outcome, first_step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        None
    );
    assert!(!first_step_outcome.any_overflowed());
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET))
            .unwrap(),
        0x0000
    );

    let (second_step_outcome, second_step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFFE
    );
    assert_eq!(second_step_outcome.overflow_count(GbaTimerId::Timer0), 1);
    assert_eq!(
        first_overflow_post_event_cycle_count(second_step_outcome, second_step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        Some(0)
    );
    assert!(second_step_outcome.any_overflowed());
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET))
            .unwrap(),
        0x0008
    );
}

#[test]
fn writing_reload_while_running_only_changes_the_next_reload_value() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFF0);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();
    step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    timer_controller.write_reload(GbaTimerId::Timer0, 0x1234);

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFF1
    );

    step_timer(&mut timer_controller, &mut register_bank, 15).unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0x1234
    );
}

#[test]
fn eventless_stepping_updates_the_visible_counter_readback_once_the_chunk_finishes() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFF0);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    assert!(timer_controller.can_step_eventlessly(8));

    timer_controller
        .step_eventlessly(&mut register_bank, 8)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFF8
    );
}

#[test]
fn timer_zero_ignores_the_count_up_mode_bit() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0084)
        .unwrap();

    let (step_outcome, step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer0), 1);
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        Some(0)
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xFFFF
    );
}

#[test]
fn cascades_direct_timer_overflows_into_enabled_count_up_timers() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller.write_reload(GbaTimerId::Timer1, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer1, 0x00C4)
        .unwrap();

    let (step_outcome, step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 1).unwrap();

    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer0), 1);
    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer1), 1);
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        Some(0)
    );
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer1),
        Some(0)
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM1CNT_LO_OFFSET))
            .unwrap(),
        0xFFFF
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM1CNT_HI_OFFSET))
            .unwrap(),
        0x00C4
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET))
            .unwrap(),
        0x0010
    );
}

#[test]
fn records_the_remaining_cycles_after_a_direct_timer_first_overflow_within_one_step() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFE);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let (step_outcome, step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 5).unwrap();

    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer0), 2);
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        Some(3)
    );
    assert_eq!(
        overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0, 1),
        Some(1)
    );
    assert_eq!(
        overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0, 2),
        None
    );
}

#[test]
fn cascaded_count_up_timers_preserve_the_source_overflow_timing_metadata() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller.write_reload(GbaTimerId::Timer1, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0081)
        .unwrap();
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer1, 0x0084)
        .unwrap();

    let (step_outcome, step_overflow_counts) = step_timer(&mut timer_controller, &mut register_bank, 67).unwrap();

    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer0), 1);
    assert_eq!(step_outcome.overflow_count(GbaTimerId::Timer1), 1);
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer0),
        Some(3)
    );
    assert_eq!(
        first_overflow_post_event_cycle_count(step_outcome, step_overflow_counts.as_slice(), GbaTimerId::Timer1),
        Some(3)
    );
}

fn step_timer(
    timer_controller: &mut GbaTimerController,
    register_bank: &mut GbaIoRegisterBank,
    elapsed_cycles: u32,
) -> Result<(GbaTimerStepChunk, ScratchVec<u32>), common_errors::DolrusError> {
    let mut overflow_post_event_cycle_count_scratch = ScratchVec::new();
    let step_chunk = timer_controller.step_into_scratch(register_bank, elapsed_cycles, &mut overflow_post_event_cycle_count_scratch)?;
    Ok((step_chunk, overflow_post_event_cycle_count_scratch))
}

fn first_overflow_post_event_cycle_count(
    timer_step_chunk: GbaTimerStepChunk,
    timer_overflow_cycle_counts: &[u32],
    timer_id: GbaTimerId,
) -> Option<u32> {
    overflow_post_event_cycle_count(timer_step_chunk, timer_overflow_cycle_counts, timer_id, 0)
}

fn overflow_post_event_cycle_count(
    timer_step_chunk: GbaTimerStepChunk,
    timer_overflow_cycle_counts: &[u32],
    timer_id: GbaTimerId,
    overflow_index: usize,
) -> Option<u32> {
    timer_step_chunk
        .overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id)
        .get(overflow_index)
        .copied()
}
