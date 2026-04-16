use common_errors::DolrusError;
use emulation_gba_input::{GBA_KEY_MASK, GbaKey};

const VALID_PRESSED_KEYS_DESCRIPTION: &str = "A,B,SELECT,START,RIGHT,LEFT,UP,DOWN,R,L,NONE";
const PRESSED_KEY_SEPARATOR_CHARACTERS: [char; 3] = ['+', ',', '|'];
const ORDERED_GBA_KEYS: [GbaKey; 10] = [
    GbaKey::A,
    GbaKey::B,
    GbaKey::Select,
    GbaKey::Start,
    GbaKey::Right,
    GbaKey::Left,
    GbaKey::Up,
    GbaKey::Down,
    GbaKey::R,
    GbaKey::L,
];

pub(crate) fn parse_pressed_keys_mask_text(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    if raw_value.eq_ignore_ascii_case("none") {
        return Ok(0);
    }

    if is_numeric_pressed_keys_mask_text(raw_value) {
        let pressed_keys_mask = parse_numeric_pressed_keys_mask(raw_value, value_name, flag)?;
        return validate_pressed_keys_mask(pressed_keys_mask, raw_value, value_name, flag);
    }

    parse_named_pressed_keys_mask(raw_value, value_name, flag)
}

pub(crate) fn format_pressed_keys_labels(pressed_keys_mask: u16) -> String {
    let normalized_pressed_keys_mask = pressed_keys_mask & GBA_KEY_MASK;
    if normalized_pressed_keys_mask == 0 {
        return "NONE".to_owned();
    }

    ORDERED_GBA_KEYS
        .into_iter()
        .filter(|gba_key| normalized_pressed_keys_mask & gba_key.bit_mask() != 0)
        .map(format_gba_key_label)
        .collect::<Vec<_>>()
        .join("+")
}

fn is_numeric_pressed_keys_mask_text(raw_value: &str) -> bool {
    raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
        .is_some_and(|hex_value| !hex_value.is_empty())
        || raw_value.chars().all(|character| character.is_ascii_digit())
}

fn parse_numeric_pressed_keys_mask(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    if let Some(hex_value) = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
    {
        return u16::from_str_radix(hex_value, 16)
            .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} mask '{}' after {flag}: {error}", raw_value)));
    }

    raw_value
        .parse::<u16>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} mask '{}' after {flag}: {error}", raw_value)))
}

fn parse_named_pressed_keys_mask(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    let mut pressed_keys_mask = 0u16;

    for key_token in raw_value.split(PRESSED_KEY_SEPARATOR_CHARACTERS) {
        let trimmed_key_token = key_token.trim();
        if trimmed_key_token.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected non-empty {value_name} key names after {flag}, but received '{}'",
                raw_value
            )));
        }

        if trimmed_key_token.eq_ignore_ascii_case("none") {
            return Err(DolrusError::new(format!(
                "app-headless expected {value_name} key names after {flag} to use NONE by itself, but received '{}'",
                raw_value
            )));
        }

        let gba_key = parse_gba_key_name(trimmed_key_token).ok_or_else(|| {
            DolrusError::new(format!(
                "app-headless could not parse {value_name} key name '{}' after {flag}; expected one of {}",
                trimmed_key_token, VALID_PRESSED_KEYS_DESCRIPTION
            ))
        })?;
        pressed_keys_mask |= gba_key.bit_mask();
    }

    validate_pressed_keys_mask(pressed_keys_mask, raw_value, value_name, flag)
}

fn validate_pressed_keys_mask(
    pressed_keys_mask: u16,
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    if pressed_keys_mask & !GBA_KEY_MASK == 0 {
        return Ok(pressed_keys_mask);
    }

    Err(DolrusError::new(format!(
        "app-headless expected {value_name} mask '{}' after {flag} to stay within the 10 GBA keypad bits (0x{GBA_KEY_MASK:04X})",
        raw_value
    )))
}

fn parse_gba_key_name(key_name: &str) -> Option<GbaKey> {
    if key_name.eq_ignore_ascii_case("A") {
        return Some(GbaKey::A);
    }
    if key_name.eq_ignore_ascii_case("B") {
        return Some(GbaKey::B);
    }
    if key_name.eq_ignore_ascii_case("SELECT") {
        return Some(GbaKey::Select);
    }
    if key_name.eq_ignore_ascii_case("START") {
        return Some(GbaKey::Start);
    }
    if key_name.eq_ignore_ascii_case("RIGHT") {
        return Some(GbaKey::Right);
    }
    if key_name.eq_ignore_ascii_case("LEFT") {
        return Some(GbaKey::Left);
    }
    if key_name.eq_ignore_ascii_case("UP") {
        return Some(GbaKey::Up);
    }
    if key_name.eq_ignore_ascii_case("DOWN") {
        return Some(GbaKey::Down);
    }
    if key_name.eq_ignore_ascii_case("R") {
        return Some(GbaKey::R);
    }
    if key_name.eq_ignore_ascii_case("L") {
        return Some(GbaKey::L);
    }

    None
}

fn format_gba_key_label(gba_key: GbaKey) -> &'static str {
    match gba_key {
        GbaKey::A => "A",
        GbaKey::B => "B",
        GbaKey::Select => "SELECT",
        GbaKey::Start => "START",
        GbaKey::Right => "RIGHT",
        GbaKey::Left => "LEFT",
        GbaKey::Up => "UP",
        GbaKey::Down => "DOWN",
        GbaKey::R => "R",
        GbaKey::L => "L",
    }
}

#[cfg(test)]
mod tests {
    use super::{format_pressed_keys_labels, parse_pressed_keys_mask_text};

    #[test]
    fn parse_pressed_keys_mask_text_accepts_numeric_masks() {
        assert_eq!(
            parse_pressed_keys_mask_text("0x0009", "pressed-key step", "--pressed-keys-step").unwrap(),
            0x0009
        );
        assert_eq!(parse_pressed_keys_mask_text("9", "pressed-key step", "--pressed-keys-step").unwrap(), 0x0009);
    }

    #[test]
    fn parse_pressed_keys_mask_text_accepts_named_key_sets_case_insensitively() {
        assert_eq!(
            parse_pressed_keys_mask_text("A+start", "pressed-key step", "--pressed-keys-step").unwrap(),
            0x0009
        );
        assert_eq!(
            parse_pressed_keys_mask_text("left|up", "pressed-key step", "--pressed-keys-step").unwrap(),
            0x0060
        );
        assert_eq!(parse_pressed_keys_mask_text("none", "pressed-key step", "--pressed-keys-step").unwrap(), 0x0000);
    }

    #[test]
    fn parse_pressed_keys_mask_text_rejects_masks_outside_the_gba_keypad_range() {
        let error = parse_pressed_keys_mask_text("0x0400", "pressed-key step", "--pressed-keys-step").unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected pressed-key step mask '0x0400' after --pressed-keys-step to stay within the 10 GBA keypad bits (0x03FF)"
        );
    }

    #[test]
    fn parse_pressed_keys_mask_text_rejects_unknown_key_names() {
        let error = parse_pressed_keys_mask_text("A+Turbo", "pressed-key step", "--pressed-keys-step").unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless could not parse pressed-key step key name 'Turbo' after --pressed-keys-step; expected one of A,B,SELECT,START,RIGHT,LEFT,UP,DOWN,R,L,NONE"
        );
    }

    #[test]
    fn format_pressed_keys_labels_lists_keys_in_gba_bit_order() {
        assert_eq!(format_pressed_keys_labels(0x0000), "NONE");
        assert_eq!(format_pressed_keys_labels(0x0009), "A+START");
        assert_eq!(format_pressed_keys_labels(0x0260), "LEFT+UP+L");
    }
}
