use common_filesystem::VirtualPath;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeIplLoadMetadata {
    source_path: VirtualPath,
    byte_count: usize,
}

impl GameCubeIplLoadMetadata {
    pub fn new(
        source_path: VirtualPath,
        byte_count: usize,
    ) -> Self {
        Self { source_path, byte_count }
    }

    pub const fn source_path(&self) -> &VirtualPath {
        &self.source_path
    }

    pub const fn byte_count(&self) -> usize {
        self.byte_count
    }
}
