#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gravity {
    #[default]
    PositiveX,
    PositiveZ,
    NegativeX,
    NegativeZ,
}
