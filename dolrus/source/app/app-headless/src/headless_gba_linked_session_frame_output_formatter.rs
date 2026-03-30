use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::ConsoleKind;

use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport;

const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const GBA_VISIBLE_SCANLINE_COUNT: u16 = 160;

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
    use super::format_completed_frame_publication_lines;
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn frame_publication_formatter_is_stable_and_diffable() {
        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let run_outcome = run_gba_linked_session_on_emulation_thread(configuration).unwrap();
        let batch_report = &run_outcome.completed_frame_publication_batch_reports()[0];

        assert_eq!(
            format_completed_frame_publication_lines(batch_report),
            vec!["frame-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9D9C62FF4FAB0445".to_owned()],
        );
    }
}
