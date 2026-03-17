#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioStereoSample {
    left: i16,
    right: i16,
}

impl GbaAudioStereoSample {
    pub const fn new(
        left: i16,
        right: i16,
    ) -> Self {
        Self { left, right }
    }

    pub const fn left(self) -> i16 {
        self.left
    }

    pub const fn right(self) -> i16 {
        self.right
    }
}
