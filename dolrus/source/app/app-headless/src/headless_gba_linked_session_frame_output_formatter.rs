use std::collections::BTreeSet;

use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::{ConsoleKind, SessionId};

use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport;

const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const GBA_VISIBLE_SCANLINE_COUNT: u16 = 160;

pub(crate) fn format_completed_frame_publication_batch_lines(
    completed_frame_publication_batch_report: &HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport
) -> Vec<String> {
    let mut formatted_lines = vec![format_completed_frame_publication_batch_line(
        completed_frame_publication_batch_report,
    )];
    formatted_lines.extend(format_completed_frame_publication_lines(completed_frame_publication_batch_report));
    formatted_lines
}

pub(crate) fn format_completed_frame_publication_lines(
    completed_frame_publication_batch_report: &HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport
) -> Vec<String> {
    completed_frame_publication_batch_report
        .completed_frame_publications()
        .iter()
        .map(|completed_frame_publication| {
            format_completed_frame_publication_line(completed_frame_publication_batch_report.session_step_index(), completed_frame_publication)
        })
        .collect()
}

fn format_completed_frame_publication_batch_line(
    completed_frame_publication_batch_report: &HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport
) -> String {
    let session_id = completed_frame_publication_batch_report
        .completed_frame_publications()
        .first()
        .map(|completed_frame_publication| completed_frame_publication.console_handle().session_id)
        .unwrap_or(SessionId(0));

    format!(
        "frame-publication-batch session={} step={} completed-frame-publications={} consoles={} digest=0x{:016X} first-frame={} last-frame={}",
        session_id.0,
        format_session_step_index(completed_frame_publication_batch_report.session_step_index()),
        completed_frame_publication_batch_report.completed_frame_publication_count(),
        distinct_console_count(completed_frame_publication_batch_report.completed_frame_publications()),
        completed_frame_publication_batch_digest(completed_frame_publication_batch_report),
        format_optional_frame_index(completed_frame_publication_batch_report.first_frame_index()),
        format_optional_frame_index(completed_frame_publication_batch_report.last_frame_index()),
    )
}

fn format_completed_frame_publication_line(
    session_step_index: Option<usize>,
    completed_frame_publication: &GbaLinkedSessionCompletedFramePublication,
) -> String {
    let console_handle = completed_frame_publication.console_handle();
    let completed_frame = completed_frame_publication.completed_frame();
    let visible_frame = completed_frame.visible_frame();

    format!(
        "frame-publication session={} step={} console={} kind={} handoffs={} frame={} scanlines={} digest=0x{:016X}",
        console_handle.session_id.0,
        format_session_step_index(session_step_index),
        completed_frame_publication.console_index(),
        format_console_kind(console_handle.console_kind),
        completed_frame_publication.completed_frame_handoff_count(),
        completed_frame.frame_index().0,
        visible_frame.captured_scanline_count(),
        completed_frame_publication_digest(completed_frame_publication),
    )
}

fn format_console_kind(console_kind: ConsoleKind) -> &'static str {
    match console_kind {
        ConsoleKind::GameCube => "GameCube",
        ConsoleKind::Wii => "Wii",
        ConsoleKind::GameBoyAdvance => "GameBoyAdvance",
    }
}

fn format_session_step_index(session_step_index: Option<usize>) -> String {
    session_step_index.map_or_else(|| "pre-run".to_owned(), |session_step_index| session_step_index.to_string())
}

fn format_optional_frame_index(frame_index: Option<u64>) -> String {
    frame_index.map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string())
}

fn distinct_console_count(completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]) -> usize {
    completed_frame_publications
        .iter()
        .map(GbaLinkedSessionCompletedFramePublication::console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn completed_frame_publication_batch_digest(completed_frame_publication_batch_report: &HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for count_byte in (completed_frame_publication_batch_report.completed_frame_publication_count() as u64).to_le_bytes() {
        digest = digest_byte(digest, count_byte);
    }

    for completed_frame_publication in completed_frame_publication_batch_report.completed_frame_publications() {
        for console_index_byte in (completed_frame_publication.console_index() as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }
        for handoff_count_byte in (completed_frame_publication.completed_frame_handoff_count() as u64).to_le_bytes() {
            digest = digest_byte(digest, handoff_count_byte);
        }
        for frame_index_byte in completed_frame_publication
            .completed_frame()
            .frame_index()
            .0
            .to_le_bytes()
        {
            digest = digest_byte(digest, frame_index_byte);
        }
        for frame_digest_byte in completed_frame_publication_digest(completed_frame_publication).to_le_bytes() {
            digest = digest_byte(digest, frame_digest_byte);
        }
    }

    digest
}

// Use a lightweight stable digest so owners can diff frame output without dumping all pixels.
fn completed_frame_publication_digest(completed_frame_publication: &GbaLinkedSessionCompletedFramePublication) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;
    let visible_frame = completed_frame_publication.completed_frame().visible_frame();

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT {
        let scanline_captured = if visible_frame.scanline_captured(scanline) { 1 } else { 0 };
        digest = digest_byte(digest, scanline_captured);

        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            continue;
        };

        for color in scanline_colors.iter() {
            for color_byte in color.raw_value().to_le_bytes() {
                digest = digest_byte(digest, color_byte);
            }
        }
    }

    digest
}

fn digest_byte(
    digest: u64,
    byte: u8,
) -> u64 {
    (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

#[cfg(test)]
mod tests {
    use super::format_completed_frame_publication_batch_lines;
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn frame_publication_batch_formatter_is_stable_and_diffable() {
        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let run_outcome = run_gba_linked_session_on_emulation_thread(configuration).unwrap();
        let batch_report = &run_outcome.completed_frame_publication_batch_reports()[0];
        let formatted_lines = format_completed_frame_publication_batch_lines(batch_report);

        assert_eq!(formatted_lines.len(), 2);
        assert!(formatted_lines[0].starts_with("frame-publication-batch session=0 step=0 completed-frame-publications=1 consoles=1 digest=0x"));
        assert!(formatted_lines[0].ends_with(" first-frame=0 last-frame=0"));
        assert_eq!(
            formatted_lines[1],
            "frame-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9069F142270E7D45"
        );
    }
}
