#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitInclude {
    pub condition: String,
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitIdentity {
    pub installed: bool,
    pub name_set: bool,
    pub email_set: bool,
    pub includes: Vec<GitInclude>,
}
