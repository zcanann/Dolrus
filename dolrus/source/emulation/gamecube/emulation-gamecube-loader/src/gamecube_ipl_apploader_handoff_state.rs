#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeIplApploaderHandoffState {
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
}

impl GameCubeIplApploaderHandoffState {
    pub const fn from_disc_region_code(region_code: char) -> Self {
        if matches!(region_code, 'A' | 'E') {
            return Self {
                stack_pointer_register_value: 0x815E_DCA8,
                small_data_area2_base_register_value: 0x814B_5B20,
                small_data_area_base_register_value: 0x814B_4FC0,
            };
        }

        Self {
            stack_pointer_register_value: 0x8156_6550,
            small_data_area2_base_register_value: 0x8146_5CC0,
            small_data_area_base_register_value: 0x8146_5320,
        }
    }

    pub const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    pub const fn small_data_area2_base_register_value(self) -> u32 {
        self.small_data_area2_base_register_value
    }

    pub const fn small_data_area_base_register_value(self) -> u32 {
        self.small_data_area_base_register_value
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeIplApploaderHandoffState;

    #[test]
    fn uses_pal_bs2_register_seed_values_for_pal_region_codes() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code('E');

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
    }

    #[test]
    fn uses_ntsc_bs2_register_seed_values_for_non_pal_region_codes() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code('J');

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x8156_6550);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x8146_5CC0);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x8146_5320);
    }
}
