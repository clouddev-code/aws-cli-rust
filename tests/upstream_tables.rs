//! The hand-ported customization tables in `src/customize.rs` must match the
//! aws-cli checkout in `reference/aws-cli` (`argrename.py`, `removals.py`).
//! The upstream sync only moves models, so a new entry upstream shows up
//! here as a failure instead of being missed.

use awsr::customize::{ARGUMENT_RENAMES, HIDDEN_ALIASES, REMOVED_COMMANDS};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn customization(file: &str) -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("reference/aws-cli/awscli/customizations")
        .join(file);
    match std::fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("SKIP: {}: {e}", path.display());
            None
        }
    }
}

/// Single-quoted strings in `src`, ignoring comment lines.
fn quoted(src: &str) -> Vec<&str> {
    src.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .flat_map(|l| l.split('\'').skip(1).step_by(2))
        .collect()
}

/// The `NAME = { 'key': 'value', ... }` dict at the top level of `src`.
fn dict(src: &str, name: &str) -> BTreeSet<(String, String)> {
    let start = src
        .find(&format!("\n{name} = {{"))
        .unwrap_or_else(|| panic!("{name} not found"));
    let body = &src[start..];
    let body = &body[..body.find("\n}").unwrap()];
    let strings = quoted(body);
    assert!(strings.len().is_multiple_of(2), "{name}: unpaired strings");
    strings
        .chunks(2)
        .map(|kv| (kv[0].to_string(), kv[1].to_string()))
        .collect()
}

fn table(entries: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn argument_renames_match_argrename_py() {
    let Some(src) = customization("argrename.py") else {
        return;
    };
    assert_eq!(table(ARGUMENT_RENAMES), dict(&src, "ARGUMENT_RENAMES"));
    assert_eq!(table(HIDDEN_ALIASES), dict(&src, "HIDDEN_ALIASES"));
}

#[test]
fn removed_commands_match_removals_py() {
    let Some(src) = customization("removals.py") else {
        return;
    };
    let mut upstream = BTreeSet::new();
    for call in src.split("cmd_remover.remove(").skip(1) {
        let call = &call[..call.find("\n    )").unwrap()];
        let service = call
            .split("on_event='building-command-table.")
            .nth(1)
            .and_then(|s| s.split('\'').next())
            .unwrap_or_else(|| panic!("no on_event in {call}"));
        let commands = call.split("remove_commands=").nth(1).unwrap();
        for command in quoted(&commands[..commands.find(']').unwrap()]) {
            upstream.insert((service.to_string(), command.to_string()));
        }
    }
    let ours: BTreeSet<_> = REMOVED_COMMANDS
        .iter()
        .flat_map(|(service, commands)| {
            commands
                .iter()
                .map(|c| (service.to_string(), c.to_string()))
        })
        .collect();
    assert_eq!(ours, upstream);
}
