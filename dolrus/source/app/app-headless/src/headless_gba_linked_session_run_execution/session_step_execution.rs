use common_errors::DolrusError;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
use crate::headless_gba_linked_session_machine_media_collection::collect_machine_media_snapshot;
use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
use crate::headless_gba_linked_session_owner_step_updates::{
    HeadlessGbaLinkedSessionOwnerStepCursor, HeadlessGbaLinkedSessionOwnerStepScripts, apply_owner_updates_for_session_step,
};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;

pub(super) fn run_until_completed_frame_publication_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    owner_step_results: &mut HeadlessGbaLinkedSessionOwnerStepResults,
    elapsed_cycles_per_step: u32,
    target_completed_frame_publication_count: usize,
    max_session_step_count: Option<usize>,
) -> Result<HeadlessGbaLinkedSessionRunTermination, DolrusError> {
    apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;

    if run_report.completed_frame_publication_count() >= target_completed_frame_publication_count {
        return Ok(HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
    }

    if max_session_step_count.is_some_and(|max_session_step_count| run_report.session_step_count() >= max_session_step_count) {
        return Ok(HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
    }

    if elapsed_cycles_per_step == 0 {
        return Err(DolrusError::new(format!(
            "app-headless cannot reach {target_completed_frame_publication_count} completed frame publications with a zero-cycle step size"
        )));
    }

    while run_report.completed_frame_publication_count() < target_completed_frame_publication_count {
        if max_session_step_count.is_some_and(|max_session_step_count| run_report.session_step_count() >= max_session_step_count) {
            return Ok(HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
        }

        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached)
}

pub(super) fn run_until_visible_frame_publication_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    owner_step_results: &mut HeadlessGbaLinkedSessionOwnerStepResults,
    elapsed_cycles_per_step: u32,
    target_visible_frame_publication_count: usize,
    max_session_step_count: Option<usize>,
) -> Result<HeadlessGbaLinkedSessionRunTermination, DolrusError> {
    if target_visible_frame_publication_count == 0 {
        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        return Ok(HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached);
    }

    apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;

    prune_blank_completed_frame_publications_before_first_visible_output(linked_session_driver, run_report, 0)?;
    let mut visible_frame_publication_count = currently_visible_completed_frame_publication_count(linked_session_driver, run_report)?;
    if visible_frame_publication_count >= target_visible_frame_publication_count {
        return Ok(HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached);
    }

    if max_session_step_count.is_some_and(|max_session_step_count| run_report.session_step_count() >= max_session_step_count) {
        return Ok(HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
    }

    if elapsed_cycles_per_step == 0 {
        return Err(DolrusError::new(format!(
            "app-headless cannot reach {target_visible_frame_publication_count} visible frame publications with a zero-cycle step size"
        )));
    }

    while visible_frame_publication_count < target_visible_frame_publication_count {
        if max_session_step_count.is_some_and(|max_session_step_count| run_report.session_step_count() >= max_session_step_count) {
            return Ok(HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
        }

        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;

        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
        prune_blank_completed_frame_publications_before_first_visible_output(linked_session_driver, run_report, visible_frame_publication_count)?;
        visible_frame_publication_count = currently_visible_completed_frame_publication_count(linked_session_driver, run_report)?;
    }

    Ok(HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached)
}

pub(super) fn run_for_session_step_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    owner_step_results: &mut HeadlessGbaLinkedSessionOwnerStepResults,
    elapsed_cycles_per_step: u32,
    target_session_step_count: usize,
) -> Result<HeadlessGbaLinkedSessionRunTermination, DolrusError> {
    if target_session_step_count == 0 {
        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        return Ok(HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached);
    }

    while run_report.session_step_count() < target_session_step_count {
        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached)
}

pub(super) fn run_until_pending_joybus_host_work_batch_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    owner_step_results: &mut HeadlessGbaLinkedSessionOwnerStepResults,
    target_pending_joybus_host_work_batch_count: usize,
) -> Result<HeadlessGbaLinkedSessionRunTermination, DolrusError> {
    if target_pending_joybus_host_work_batch_count == 0 {
        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        return Ok(HeadlessGbaLinkedSessionRunTermination::JoybusHostWorkTargetReached);
    }

    while run_report.blocked_joybus_host_work_reports().len() < target_pending_joybus_host_work_batch_count {
        let session_step_index = run_report.session_step_count();
        apply_owner_updates_for_current_session_step(linked_session_driver, owner_step_scripts, owner_step_cursor, run_report, owner_step_results)?;
        run_report.record_blocked_joybus_host_work_batch(
            session_step_index,
            linked_session_driver.wait_for_and_service_pending_joybus_host_command_batch()?,
        );
        run_report.record_completed_frame_publication_batch(Some(session_step_index), linked_session_driver.drain_completed_frame_publications());
        run_report.record_session_step();
    }

    Ok(HeadlessGbaLinkedSessionRunTermination::JoybusHostWorkTargetReached)
}

pub(super) fn collect_machine_media_snapshots(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver
) -> Result<Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| collect_machine_media_snapshot(linked_session_driver, console_index))
        .collect()
}

pub(super) fn collect_machine_cartridge_save_bytes(linked_session_driver: &HeadlessGbaLinkedSessionDriver) -> Result<Vec<Option<Vec<u8>>>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| linked_session_driver.cartridge_save_bytes(console_index))
        .collect()
}

fn currently_visible_completed_frame_publication_count(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    run_report: &HeadlessGbaLinkedSessionRunReport,
) -> Result<usize, DolrusError> {
    if run_report.completed_frame_publication_count() == 0 {
        return Ok(0);
    }

    if any_loaded_machine_display_unblanked(linked_session_driver)? {
        return Ok(run_report.completed_frame_publication_count());
    }

    Ok(0)
}

fn prune_blank_completed_frame_publications_before_first_visible_output(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    visible_frame_publication_count: usize,
) -> Result<(), DolrusError> {
    if visible_frame_publication_count != 0
        || run_report.completed_frame_publication_count() == 0
        || any_loaded_machine_display_unblanked(linked_session_driver)?
    {
        return Ok(());
    }

    run_report.discard_completed_frame_publications();
    Ok(())
}

fn execute_next_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    elapsed_cycles_per_step: u32,
) -> Result<(), DolrusError> {
    let (_step_report, blocked_joybus_host_work_batch) = linked_session_driver.step_and_service_blocked_joybus_host_work(elapsed_cycles_per_step)?;
    if let Some(blocked_joybus_host_work_batch) = blocked_joybus_host_work_batch {
        run_report.record_blocked_joybus_host_work_batch(run_report.session_step_count(), blocked_joybus_host_work_batch);
        return Ok(());
    }

    run_report.record_session_step();
    run_report.record_completed_frame_publication_batch(
        Some(run_report.session_step_count() - 1),
        linked_session_driver.drain_completed_frame_publications(),
    );

    Ok(())
}

fn any_loaded_machine_display_unblanked(linked_session_driver: &HeadlessGbaLinkedSessionDriver) -> Result<bool, DolrusError> {
    let console_count = linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len();

    for console_index in 0..console_count {
        if linked_session_driver
            .current_machine_load_report(console_index)?
            .is_none()
        {
            continue;
        }

        if !linked_session_driver
            .linked_session()
            .machine(console_index)?
            .display_state()?
            .forced_blank()
        {
            return Ok(true);
        }
    }

    Ok(false)
}

fn apply_owner_updates_for_current_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    owner_step_results: &mut HeadlessGbaLinkedSessionOwnerStepResults,
) -> Result<(), DolrusError> {
    let applied_state_mutation = apply_owner_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts,
        owner_step_cursor,
        run_report.session_step_count(),
        owner_step_results,
    )?;

    if applied_state_mutation && run_report.session_step_count() == 0 {
        run_report.discard_pre_run_completed_frame_publications();
    }

    Ok(())
}
