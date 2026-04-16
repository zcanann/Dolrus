use emulation_session_types::SessionId;

use crate::headless_gba_keypad_text::format_pressed_keys_labels;
use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;

pub(crate) fn format_applied_input_update_line(
    session_id: SessionId,
    applied_input_update: &HeadlessGbaLinkedSessionAppliedInputUpdate,
) -> String {
    format!(
        "input-update session={} step={} console={} kind=GameBoyAdvance pressed-keys=0x{:04X} pressed-keys-labels={} keypad-irq-requested={}",
        session_id.0,
        applied_input_update.session_step_index(),
        applied_input_update.console_index(),
        applied_input_update.pressed_keys_mask(),
        format_pressed_keys_labels(applied_input_update.pressed_keys_mask()),
        applied_input_update.keypad_irq_requested(),
    )
}

#[cfg(test)]
mod tests {
    use emulation_session_types::SessionId;

    use super::format_applied_input_update_line;
    use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;

    #[test]
    fn input_update_formatter_is_stable_and_diffable() {
        let applied_input_update = HeadlessGbaLinkedSessionAppliedInputUpdate::new(3, 1, 0x0009, true);

        assert_eq!(
            format_applied_input_update_line(SessionId(203), &applied_input_update),
            "input-update session=203 step=3 console=1 kind=GameBoyAdvance pressed-keys=0x0009 pressed-keys-labels=A+START keypad-irq-requested=true"
        );
    }
}
