//! The hand-ported tables in `src/customize.rs` and `src/naming.rs` must
//! match the aws-cli checkout in `reference/aws-cli` (`argrename.py`,
//! `removals.py`, the `_xform_cache` in `botocore/__init__.py`). The upstream
//! sync only moves models, so a new entry upstream shows up here as a
//! failure instead of being missed.

use awsr::customize::{ARGUMENT_RENAMES, HIDDEN_ALIASES, REMOVED_COMMANDS};
use awsr::naming::OVERRIDES;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// `file` under `reference/aws-cli/awscli`, or `None` without the checkout.
fn upstream(file: &str) -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("reference/aws-cli/awscli")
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
    let Some(src) = upstream("customizations/argrename.py") else {
        return;
    };
    assert_eq!(table(ARGUMENT_RENAMES), dict(&src, "ARGUMENT_RENAMES"));
    assert_eq!(table(HIDDEN_ALIASES), dict(&src, "HIDDEN_ALIASES"));
}

#[test]
fn removed_commands_match_removals_py() {
    let Some(src) = upstream("customizations/removals.py") else {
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

#[test]
fn name_overrides_match_xform_cache() {
    let Some(src) = upstream("botocore/__init__.py") else {
        return;
    };
    let start = src
        .find("\n_xform_cache = {")
        .expect("_xform_cache not found");
    let body = &src[start..];
    let body = &body[..body.find("\n}").unwrap()];
    // Entries are `('CamelName', sep): 'transformed'`.
    let strings = quoted(body);
    assert!(strings.len().is_multiple_of(3), "_xform_cache: odd entries");
    // OVERRIDES keeps the `_` form and derives the `-` one, so both forms of
    // a name must collapse to one entry.
    let cache: BTreeSet<_> = strings
        .chunks(3)
        .map(|e| (e[0].to_string(), e[2].replace(e[1], "_")))
        .collect();
    assert_eq!(table(OVERRIDES), cache);
}
