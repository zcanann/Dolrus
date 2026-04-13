use crate::GameCubeIplLoadMetadata;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeIplImage {
    load_metadata: GameCubeIplLoadMetadata,
    bytes: Vec<u8>,
}

impl GameCubeIplImage {
    pub fn new(
        load_metadata: GameCubeIplLoadMetadata,
        bytes: Vec<u8>,
    ) -> Self {
        Self { load_metadata, bytes }
    }

    pub const fn load_metadata(&self) -> &GameCubeIplLoadMetadata {
        &self.load_metadata
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }
}
