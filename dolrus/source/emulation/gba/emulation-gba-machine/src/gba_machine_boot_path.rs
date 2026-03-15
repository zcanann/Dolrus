#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineBootPath {
    Bios,
    SkipBios,
    Multiboot,
}
