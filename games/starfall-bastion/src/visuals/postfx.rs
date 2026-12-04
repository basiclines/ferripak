#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectPass {
    #[default]
    Direct,
    Bloom,
    Reflection,
    Shadow,
}
