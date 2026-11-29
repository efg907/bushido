//! The merge of bushido's settings into a user's `settings.json` (ADR 0007).
//!
//! `settings.json` is open-ended JSON that belongs to the user, so it stays a [`Value`]; every
//! shape this module relies on is checked on the way in.

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::hook::Hook;

/// A `settings.json` object.
pub type Settings = Map<String, Value>;

/// What can stop a merge.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The text is not JSON.
    #[error("settings.json is not valid JSON ({0}). Fix the file, or move it aside and re-run")]
    Invalid(#[from] serde_json::Error),
    /// The file is valid JSON but not an object.
    #[error("settings.json must hold a JSON object. Fix the file, or move it aside and re-run")]
    NotAnObject,
    /// A key bushido merges holds something other than the expected type.
    #[error("`{key}` in settings.json must be {expected}. Fix it, or remove the key, and re-run")]
    WrongType {
        /// The dotted key.
        key: &'static str,
        /// The type that was expected.
        expected: &'static str,
    },
    /// A built-in pattern does not compile.
    #[error("a built-in pattern does not compile ({0}). This is a bug in bushido")]
    Pattern(#[from] regex::Error),
    /// The path of the binary cannot be written into a shell command safely.
    #[error(
        "cannot register hooks for a binary at {0:?}: the path must be UTF-8 with no double quote or backslash"
    )]
    UnquotableBinary(String),
}

/// Parses the text of a `settings.json`.
///
/// # Errors
/// Returns [`SettingsError`] when the text is not a JSON object.
pub fn parse(text: &str) -> Result<Settings, SettingsError> {
    match serde_json::from_str(text)? {
        Value::Object(settings) => Ok(settings),
        _ => Err(SettingsError::NotAnObject),
    }
}

/// The absolute path of the `bushido` binary, checked once so it can sit inside double quotes.
#[derive(Debug, Clone)]
pub struct BinaryPath(String);

impl BinaryPath {
    /// # Errors
    /// Returns [`SettingsError::UnquotableBinary`] for a path the shell would misread.
    pub fn new(path: &std::path::Path) -> Result<Self, SettingsError> {
        match path.to_str() {
            Some(text) if !text.contains(['"', '\\', '\n']) => Ok(Self(text.to_owned())),
            _ => Err(SettingsError::UnquotableBinary(path.display().to_string())),
        }
    }
}

impl BinaryPath {
    /// The path itself.
    #[must_use]
    pub fn as_path(&self) -> &std::path::Path {
        std::path::Path::new(&self.0)
    }

    /// Whether the binary sits in a Cargo build directory, which `cargo clean` deletes.
    #[must_use]
    pub fn is_cargo_build_output(&self) -> bool {
        let parts: Vec<&str> = self.0.split('/').collect();
        let profile = |part: &str| matches!(part, "debug" | "release");
        parts
            .windows(2)
            .any(|pair| pair[0] == "target" && profile(pair[1]))
            || parts
                .windows(3)
                .any(|three| three[0] == "target" && profile(three[2]))
    }
}

/// The hook groups bushido registers, keyed by event, in registration order.
fn hook_groups(binary: &BinaryPath) -> Vec<(&'static str, Vec<Value>)> {
    let mut events: Vec<(&'static str, Vec<Value>)> = Vec::new();
    for hook in Hook::ALL {
        let mut group = Map::new();
        if let Some(matcher) = hook.matcher() {
            group.insert("matcher".into(), json!(matcher));
        }
        group.insert(
            "hooks".into(),
            json!([{
                "type": "command",
                "command": format!("\"{}\" hook {}", binary.0, hook.name()),
                "timeout": hook.timeout_seconds(),
            }]),
        );
        let group = Value::Object(group);
        match events.iter_mut().find(|(event, _)| *event == hook.event()) {
            Some((_, groups)) => groups.push(group),
            None => events.push((hook.event(), vec![group])),
        }
    }
    events
}

/// The pattern for a command that runs a bushido hook, or the shell script an earlier version
/// installed.
fn ours_pattern() -> String {
    let names = Hook::ALL.map(Hook::name).join("|");
    format!(r#"(\.claude/hooks/({names})\.sh|bushido"? hook ({names}))$"#)
}

fn is_ours(group: &Value, ours: &Regex) -> bool {
    group["hooks"].as_array().is_some_and(|hooks| {
        hooks
            .iter()
            .filter_map(|h| h["command"].as_str())
            .any(|command| ours.is_match(command))
    })
}

/// Recursive merge of objects; anything else from `over` replaces `base`.
fn deep_merge(base: &Settings, over: &Settings) -> Settings {
    let mut merged = base.clone();
    for (key, value) in over {
        let next = match (merged.get(key), value) {
            (Some(Value::Object(b)), Value::Object(o)) => Value::Object(deep_merge(b, o)),
            _ => value.clone(),
        };
        merged.insert(key.clone(), next);
    }
    merged
}

/// The items of `first` then the new items of `second`, each once, in order.
fn union(first: &[Value], second: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for item in first.iter().chain(second) {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

/// The array at `path`, empty when a step is missing.
fn array_at<'a>(
    settings: &'a Settings,
    path: &[&str],
    key: &'static str,
) -> Result<&'a [Value], SettingsError> {
    let Some((first, rest)) = path.split_first() else {
        return Ok(&[]);
    };
    let Some(mut at) = settings.get(*first) else {
        return Ok(&[]);
    };
    for step in rest {
        match at.get(step) {
            Some(next) => at = next,
            None => return Ok(&[]),
        }
    }
    at.as_array()
        .map(Vec::as_slice)
        .ok_or(SettingsError::WrongType {
            key,
            expected: "an array",
        })
}

/// The object under `key`, created when absent.
fn section<'a>(
    settings: &'a mut Settings,
    key: &'static str,
) -> Result<&'a mut Settings, SettingsError> {
    match settings.entry(key).or_insert_with(|| json!({})) {
        Value::Object(inner) => Ok(inner),
        _ => Err(SettingsError::WrongType {
            key,
            expected: "an object",
        }),
    }
}

/// Merges bushido's settings into the user's.
///
/// The user's keys win. Each permission list becomes the union of the user's and the shipped
/// list in that order, because a `!` carve-out applies only to rules listed before it. Hook
/// groups bushido owns are replaced by this version's, and the user's own are kept.
///
/// # Errors
/// Returns [`SettingsError`] when the user's file does not have the shape the merge needs.
pub fn merge(
    current: &Settings,
    shipped: &Settings,
    binary: &BinaryPath,
) -> Result<Settings, SettingsError> {
    let mut result = deep_merge(shipped, current);

    for list in ["allow", "ask", "deny"] {
        let merged = union(
            array_at(current, &["permissions", list], "permissions list")?,
            array_at(shipped, &["permissions", list], "permissions list")?,
        );
        let permissions = section(&mut result, "permissions")?;
        if list == "allow" && merged.is_empty() {
            permissions.shift_remove(list);
        } else {
            permissions.insert(list.into(), Value::Array(merged));
        }
    }

    let ours = Regex::new(&ours_pattern())?;
    let mut hooks = match current.get("hooks") {
        None => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => {
            return Err(SettingsError::WrongType {
                key: "hooks",
                expected: "an object",
            });
        }
    };
    for (event, shipped_groups) in hook_groups(binary) {
        let mut groups: Vec<Value> = match hooks.get(event) {
            None => Vec::new(),
            Some(Value::Array(groups)) => groups
                .iter()
                .filter(|g| !is_ours(g, &ours))
                .cloned()
                .collect(),
            Some(_) => {
                return Err(SettingsError::WrongType {
                    key: "hooks.<event>",
                    expected: "an array",
                });
            }
        };
        groups.extend(shipped_groups);
        hooks.insert(event.into(), Value::Array(groups));
    }
    result.insert("hooks".into(), Value::Object(hooks));
    Ok(result)
}

const CONTAINMENT_PREFIX: &str = "**Host containment**";
const CONTAINMENT: &str = "**Host containment**: Claude Code Bash sandbox enabled (OS-enforced filesystem and network limits). Hooks, file tools, and MCP servers run outside the sandbox on an ordinary developer machine";

/// Turns on the Bash sandbox with bushido's profile (ADR 0001) and tells auto mode.
///
/// # Errors
/// Returns [`SettingsError`] when a list the profile extends is not an array.
pub fn enable_sandbox(settings: &Settings, profile: &Settings) -> Result<Settings, SettingsError> {
    let mut result = settings.clone();
    let sandbox = section(&mut result, "sandbox")?;
    sandbox.insert("enabled".into(), json!(true));
    for (parent, key) in [("network", "allowedDomains"), ("filesystem", "allowWrite")] {
        let current = array_at(settings, &["sandbox", parent, key], "sandbox list")?;
        let shipped = array_at(profile, &["sandbox", parent, key], "sandbox list")?;
        section(sandbox, parent)?.insert(key.into(), Value::Array(union(current, shipped)));
    }
    let excluded = union(
        array_at(
            settings,
            &["sandbox", "excludedCommands"],
            "sandbox.excludedCommands",
        )?,
        array_at(
            profile,
            &["sandbox", "excludedCommands"],
            "sandbox.excludedCommands",
        )?,
    );
    sandbox.insert("excludedCommands".into(), Value::Array(excluded));

    if let Some(Value::Array(environment)) = result
        .get_mut("autoMode")
        .and_then(|auto| auto.get_mut("environment"))
    {
        for line in environment.iter_mut() {
            if line
                .as_str()
                .is_some_and(|text| text.starts_with(CONTAINMENT_PREFIX))
            {
                *line = json!(CONTAINMENT);
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proptest::prelude::*;

    use super::*;

    fn binary() -> BinaryPath {
        BinaryPath::new(Path::new("/opt/bin/bushido")).expect("a plain path")
    }

    fn obj(value: Value) -> Settings {
        match value {
            Value::Object(map) => map,
            other => panic!("not an object: {other}"),
        }
    }

    fn shipped() -> Settings {
        obj(json!({"permissions": {
            "ask": ["Bash(git push *)"],
            "deny": ["Read(.env)", "Read(.env.*)", "Read(!.env.example)"],
        }}))
    }

    fn commands(settings: &Settings) -> Vec<String> {
        settings["hooks"]
            .as_object()
            .into_iter()
            .flat_map(|events| events.values())
            .flat_map(|groups| groups.as_array().into_iter().flatten())
            .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
            .filter_map(|hook| hook["command"].as_str().map(str::to_owned))
            .collect()
    }

    fn merged(current: Value) -> Settings {
        merge(&obj(current), &shipped(), &binary()).expect("merges")
    }

    #[test]
    fn an_empty_settings_file_gets_every_hook_once_with_its_timeout() {
        let result = merged(json!({}));
        for hook in Hook::ALL {
            let command = format!("\"/opt/bin/bushido\" hook {}", hook.name());
            assert_eq!(
                commands(&result).iter().filter(|c| **c == command).count(),
                1,
                "{}",
                hook.name()
            );
        }
        let stop = &result["hooks"]["Stop"][0];
        assert_eq!(stop["hooks"][0]["timeout"], 600);
        assert!(stop.get("matcher").is_none());
        assert_eq!(result["hooks"]["PreToolUse"][1]["matcher"], "Edit|Write");
    }

    #[test]
    fn the_carve_out_stays_after_the_rule_it_carves_from() {
        let deny =
            merged(json!({"permissions": {"deny": ["Read(~/secret)"]}}))["permissions"]["deny"]
                .clone();
        let at = |rule: &str| {
            deny.as_array()
                .and_then(|rules| rules.iter().position(|r| r == rule))
        };
        assert_eq!(at("Read(~/secret)"), Some(0));
        assert!(at("Read(.env.*)") < at("Read(!.env.example)"));
    }

    #[test]
    fn the_users_keys_and_hooks_survive_and_an_old_script_registration_is_replaced() {
        let result = merged(json!({
            "model": "mine",
            "hooks": {"PreToolUse": [
                {"matcher": "Bash", "hooks": [{"type": "command", "command": "/usr/local/bin/mine.sh"}]},
                {"matcher": "Bash", "hooks": [{"type": "command", "command": "\"$HOME\"/.claude/hooks/guard-bash.sh", "timeout": 10}]},
            ]},
        }));
        assert_eq!(result["model"], "mine");
        let all = commands(&result);
        assert!(all.contains(&"/usr/local/bin/mine.sh".to_owned()));
        assert!(!all.iter().any(|c| c.ends_with("guard-bash.sh")));
        assert_eq!(
            all.iter()
                .filter(|c| c.ends_with("hook guard-bash"))
                .count(),
            1
        );
    }

    #[test]
    fn nested_objects_are_merged_not_replaced() {
        let shipped = obj(json!({"extra": {"shipped": 1, "both": "shipped"}}));
        let current = obj(json!({"extra": {"mine": 2, "both": "mine"}}));
        let result = merge(&current, &shipped, &binary()).expect("merges");
        assert_eq!(
            result["extra"],
            json!({"shipped": 1, "both": "mine", "mine": 2})
        );
    }

    #[test]
    fn only_an_empty_allow_list_is_dropped() {
        let permissions = merged(json!({}))["permissions"].clone();
        assert_eq!(permissions["ask"], json!(["Bash(git push *)"]));
        let bare = merge(&obj(json!({})), &obj(json!({})), &binary()).expect("merges");
        assert_eq!(bare["permissions"], json!({"ask": [], "deny": []}));
    }

    #[test]
    fn data_of_the_wrong_type_is_never_overwritten() {
        let error = merge(&obj(json!({"permissions": 3})), &shipped(), &binary())
            .expect_err("permissions must be an object");
        assert!(error.to_string().contains("`permissions`"), "{error}");
        let error = enable_sandbox(&obj(json!({"sandbox": 3})), &profile())
            .expect_err("sandbox must be an object");
        assert!(error.to_string().contains("`sandbox`"), "{error}");
    }

    #[test]
    fn an_empty_allow_list_is_left_out() {
        assert!(
            merged(json!({"permissions": {"allow": []}}))["permissions"]
                .get("allow")
                .is_none()
        );
    }

    #[test]
    fn a_file_of_the_wrong_shape_is_refused_with_a_fix() {
        assert!(matches!(parse("[]"), Err(SettingsError::NotAnObject)));
        assert!(matches!(parse("{"), Err(SettingsError::Invalid(_))));
        let error = merge(&obj(json!({"hooks": 3})), &shipped(), &binary())
            .expect_err("hooks must be an object");
        assert!(error.to_string().contains("`hooks`"), "{error}");
        let error = merge(&obj(json!({"hooks": {"Stop": 3}})), &shipped(), &binary())
            .expect_err("an event holds an array");
        assert!(error.to_string().contains("hooks.<event>"), "{error}");
        assert!(
            merge(
                &obj(json!({"permissions": {"deny": "x"}})),
                &shipped(),
                &binary()
            )
            .is_err()
        );
    }

    #[test]
    fn a_binary_in_a_build_directory_is_recognised() {
        let at = |path: &str| BinaryPath::new(Path::new(path)).expect("a plain path");
        assert!(at("/code/bushido/target/debug/bushido").is_cargo_build_output());
        assert!(at("/code/bushido/target/release/bushido").is_cargo_build_output());
        assert!(
            at("/code/bushido/target/aarch64-apple-darwin/release/bushido").is_cargo_build_output()
        );
        assert!(!at("/Users/me/.cargo/bin/bushido").is_cargo_build_output());
        assert!(!at("/opt/target/bin/bushido").is_cargo_build_output());
    }

    #[test]
    fn a_path_the_shell_would_misread_is_refused() {
        assert!(BinaryPath::new(Path::new("/a\"b/bushido")).is_err());
        assert!(BinaryPath::new(Path::new("/a b/bushido")).is_ok());
    }

    fn profile() -> Settings {
        obj(json!({"sandbox": {
            "network": {"allowedDomains": ["github.com"]},
            "filesystem": {"allowWrite": ["~/.cargo"]},
            "excludedCommands": ["gh *"],
        }}))
    }

    #[test]
    fn the_sandbox_profile_extends_the_users_lists_and_updates_the_containment_line() {
        let settings = obj(json!({
            "sandbox": {"network": {"allowedDomains": ["mine.example"]}, "excludedCommands": ["docker *"]},
            "autoMode": {"environment": ["### Org-wide", "**Host containment**: None configured"]},
        }));
        let enabled = enable_sandbox(&settings, &profile()).expect("enables");
        assert_eq!(enabled["sandbox"]["enabled"], true);
        assert_eq!(
            enabled["sandbox"]["network"]["allowedDomains"],
            json!(["mine.example", "github.com"])
        );
        assert_eq!(
            enabled["sandbox"]["filesystem"]["allowWrite"],
            json!(["~/.cargo"])
        );
        assert_eq!(
            enabled["sandbox"]["excludedCommands"],
            json!(["docker *", "gh *"])
        );
        assert_eq!(enabled["autoMode"]["environment"][0], "### Org-wide");
        assert!(
            enabled["autoMode"]["environment"][1]
                .as_str()
                .is_some_and(|l| l.contains("sandbox enabled"))
        );
    }

    #[test]
    fn enabling_the_sandbox_twice_changes_nothing_more() {
        let once = enable_sandbox(&Settings::new(), &profile()).expect("enables");
        assert_eq!(enable_sandbox(&once, &profile()).expect("enables"), once);
    }

    fn rules() -> impl Strategy<Value = Vec<String>> {
        prop::collection::vec("[a-c]{1,2}", 0..5)
    }

    fn user_settings() -> impl Strategy<Value = Settings> {
        (rules(), rules(), "[a-z]{0,5}", prop::collection::vec("[a-z]{1,6}", 0..3)).prop_map(|(deny, ask, model, own)| {
            let groups: Vec<Value> = own
                .iter()
                .map(|name| json!({"matcher": "Bash", "hooks": [{"type": "command", "command": format!("/mine/{name}.sh")}]}))
                .collect();
            obj(json!({"model": model, "permissions": {"deny": deny, "ask": ask}, "hooks": {"PreToolUse": groups}}))
        })
    }

    proptest! {
        #[test]
        fn merging_twice_is_merging_once(current in user_settings()) {
            let once = merge(&current, &shipped(), &binary()).expect("merges");
            let twice = merge(&once, &shipped(), &binary()).expect("merges");
            prop_assert_eq!(once, twice);
        }

        #[test]
        fn the_users_scalar_keys_and_own_hooks_always_survive(current in user_settings()) {
            let result = merge(&current, &shipped(), &binary()).expect("merges");
            prop_assert_eq!(&result["model"], &current["model"]);
            let own: Vec<String> = commands(&result).into_iter().filter(|c| c.starts_with("/mine/")).collect();
            prop_assert_eq!(own, commands(&current));
        }

        #[test]
        fn the_users_rules_come_first_in_their_own_order(current in user_settings()) {
            let result = merge(&current, &shipped(), &binary()).expect("merges");
            let mut expected: Vec<Value> = Vec::new();
            for rule in current["permissions"]["deny"].as_array().into_iter().flatten() {
                if !expected.contains(rule) { expected.push(rule.clone()); }
            }
            let got = result["permissions"]["deny"].as_array().cloned().unwrap_or_default();
            prop_assert_eq!(&got[..expected.len()], &expected[..]);
        }
    }
}
