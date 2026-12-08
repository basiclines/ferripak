#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshKind {
    Board,
    Moth,
    DuskSprite,
    DewLight,
    PhaseGate,
    Warden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshSpec {
    pub kind: MeshKind,
    pub detail_level: u8,
}
