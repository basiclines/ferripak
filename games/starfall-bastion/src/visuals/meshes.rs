#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Silhouette {
    #[default]
    Interceptor,
    Prism,
    Needle,
    Bulwark,
    Leader,
}
