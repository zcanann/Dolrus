use common_errors::DolrusError;

pub fn validate_gc_wii_phase_requirement(
    machine_label: &str,
    state_label: &str,
    required_phase_description: &str,
    current_phase_label: &str,
    phase_is_valid: bool,
) -> Result<(), DolrusError> {
    if phase_is_valid {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "{machine_label} {state_label} requires {required_phase_description} but the current phase is {current_phase_label}"
    )))
}

#[cfg(test)]
mod tests {
    use super::validate_gc_wii_phase_requirement;

    #[test]
    fn accepts_a_matching_phase_requirement() {
        validate_gc_wii_phase_requirement("gamecube machine", "apploader callback state", "the entry phase", "entry", true).unwrap();
    }

    #[test]
    fn rejects_a_non_matching_phase_requirement() {
        let validation_error =
            validate_gc_wii_phase_requirement("wii machine", "main DOL handoff state", "the boot-dol or main-dol-ready phase", "close", false).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is close"
        );
    }
}
