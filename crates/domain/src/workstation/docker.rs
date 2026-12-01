#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Docker {
    pub missing_packages: Vec<String>,
    pub group: Option<String>,
    pub user_in_group: bool,
    pub service_active: bool,
}
