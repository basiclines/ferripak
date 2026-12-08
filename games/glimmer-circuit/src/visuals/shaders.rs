#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderVariant {
    Gles2,
    Gl33,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaderSources<'a> {
    pub vertex: &'a str,
    pub fragment: &'a str,
}
