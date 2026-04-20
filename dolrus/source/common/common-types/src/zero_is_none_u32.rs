#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ZeroIsNoneU32(u64);

impl ZeroIsNoneU32 {
    pub const fn none() -> Self {
        Self(0)
    }

    pub const fn from_option(value: Option<u32>) -> Self {
        match value {
            Some(value) => Self(value as u64 + 1),
            None => Self::none(),
        }
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    pub const fn is_some(self) -> bool {
        self.0 != 0
    }

    pub const fn get(self) -> Option<u32> {
        if self.is_none() { None } else { Some((self.0 - 1) as u32) }
    }

    pub const fn get_or(
        self,
        default_value: u32,
    ) -> u32 {
        if self.is_none() { default_value } else { (self.0 - 1) as u32 }
    }

    pub fn set(
        &mut self,
        value: u32,
    ) {
        self.0 = u64::from(value) + 1;
    }

    pub fn set_max(
        &mut self,
        value: u32,
    ) {
        if self.is_none() {
            self.set(value);
            return;
        }

        let current_value = (self.0 - 1) as u32;
        if value > current_value {
            self.set(value);
        }
    }

    pub fn clear(&mut self) {
        self.0 = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::ZeroIsNoneU32;

    #[test]
    fn default_value_is_none() {
        let value = ZeroIsNoneU32::default();

        assert!(value.is_none());
        assert_eq!(value.get(), None);
    }

    #[test]
    fn zero_and_max_u32_round_trip() {
        let zero_value = ZeroIsNoneU32::from_option(Some(0));
        let max_value = ZeroIsNoneU32::from_option(Some(u32::MAX));

        assert_eq!(zero_value.get(), Some(0));
        assert_eq!(max_value.get(), Some(u32::MAX));
    }

    #[test]
    fn set_and_clear_update_presence() {
        let mut value = ZeroIsNoneU32::none();

        value.set(7);
        assert!(value.is_some());
        assert_eq!(value.get(), Some(7));

        value.clear();
        assert!(value.is_none());
        assert_eq!(value.get(), None);
    }
}
