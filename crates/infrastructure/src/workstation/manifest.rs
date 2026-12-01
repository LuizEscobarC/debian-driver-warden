use std::fs;
use std::path::Path;

use domain::workstation::{Repository, UserToolSpec, WorkstationProfile};
use serde_json::Value;

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn repository(value: &Value) -> Repository {
    Repository {
        name: text(value, "name"),
        provides: strings(&value["provides"]),
        list_file: text(value, "list_file"),
        source_line: text(value, "source_line"),
        key_url: text(value, "key_url"),
        keyring: text(value, "keyring"),
        fingerprint: text(value, "fingerprint"),
    }
}

fn user_tool(value: &Value) -> UserToolSpec {
    UserToolSpec {
        name: text(value, "name"),
        paths: strings(&value["paths"]),
        command: value["command"].as_str().map(str::to_owned),
        hint: text(value, "hint"),
    }
}

pub fn parse_profile(json: &str) -> WorkstationProfile {
    let document: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    WorkstationProfile {
        packages: strings(&document["packages"]),
        docker_packages: strings(&document["docker"]["packages"]),
        docker_group: document["docker"]["group"].as_str().map(str::to_owned),
        repositories: document["repositories"].as_array().into_iter().flatten().map(repository).collect(),
        user_tools: document["user_tools"].as_array().into_iter().flatten().map(user_tool).collect(),
    }
}

pub fn load_profile(path: &Path) -> WorkstationProfile {
    fs::read_to_string(path).map(|json| parse_profile(&json)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_manifest() {
        let profile = parse_profile(
            r#"{"packages":["direnv"],"docker":{"packages":["docker-ce"],"group":"docker"},
               "repositories":[{"name":"pgdg","provides":["postgresql-client-18"],"fingerprint":"ABC"}],
               "user_tools":[{"name":"uv","paths":["~/.local/bin/uv"],"command":"uv","hint":"pipx install uv"}]}"#,
        );
        assert_eq!(profile.packages, vec!["direnv"]);
        assert_eq!(profile.docker_group.as_deref(), Some("docker"));
        assert_eq!(profile.repositories[0].fingerprint, "ABC");
        assert_eq!(profile.user_tools[0].command.as_deref(), Some("uv"));
    }

    #[test]
    fn missing_or_invalid_manifest_means_an_empty_profile() {
        assert_eq!(parse_profile("not json"), WorkstationProfile::default());
    }
}
