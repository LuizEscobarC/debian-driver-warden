#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub name: String,
    pub provides: Vec<String>,
    pub list_file: String,
    pub source_line: String,
    pub key_url: String,
    pub keyring: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserToolSpec {
    pub name: String,
    pub paths: Vec<String>,
    pub command: Option<String>,
    pub hint: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkstationProfile {
    pub packages: Vec<String>,
    pub docker_packages: Vec<String>,
    pub docker_group: Option<String>,
    pub repositories: Vec<Repository>,
    pub user_tools: Vec<UserToolSpec>,
}

impl WorkstationProfile {
    pub fn repositories_for<'a>(&'a self, missing: &'a [String]) -> impl Iterator<Item = &'a Repository> {
        self.repositories
            .iter()
            .filter(move |repository| repository.provides.iter().any(|package| missing.contains(package)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pgdg() -> Repository {
        Repository {
            name: "pgdg".into(),
            provides: vec!["postgresql-client-18".into()],
            list_file: String::new(),
            source_line: String::new(),
            key_url: String::new(),
            keyring: String::new(),
            fingerprint: String::new(),
        }
    }

    #[test]
    fn selects_only_repositories_that_provide_missing_packages() {
        let profile = WorkstationProfile { repositories: vec![pgdg()], ..WorkstationProfile::default() };
        assert_eq!(profile.repositories_for(&["postgresql-client-18".into()]).count(), 1);
        assert_eq!(profile.repositories_for(&["htop".into()]).count(), 0);
    }
}
