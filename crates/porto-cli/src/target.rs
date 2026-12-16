use std::{
    io::{self, IsTerminal, Write},
    path::Path,
};

use porto_adapters::add::{Ecosystem, Manager, targets};

pub fn select(
    root: &Path,
    ecosystem: Option<Ecosystem>,
    manager_arg: Option<&str>,
) -> Result<Manager, String> {
    let manager = Manager::ALL
        .into_iter()
        .find(|manager| Some(manager.executable()) == manager_arg);
    let candidates = targets(root, ecosystem, manager)?;
    let ecosystem_labels: Vec<_> = candidates
        .iter()
        .map(|target| {
            let managers = target
                .managers
                .iter()
                .map(|manager| manager.executable())
                .collect::<Vec<_>>()
                .join(", ");
            let managers = if managers.is_empty() {
                "manager undetermined"
            } else {
                &managers
            };
            format!(
                "{} ({managers}, {})",
                target.ecosystem.label(),
                target.ecosystem.flag()
            )
        })
        .collect();
    let target = &candidates[choose("an ecosystem", &ecosystem_labels)?];
    if let Some(warning) = &target.warning {
        eprintln!("Warning: {warning}");
    }
    if target.managers.is_empty() {
        return Err(
            "No package manager selected. For JavaScript without a manager pin or lockfile, use --manager npm, pnpm, yarn, or bun."
                .into(),
        );
    }
    let manager_labels: Vec<_> = target
        .managers
        .iter()
        .map(|manager| format!("--manager {}", manager.executable()))
        .collect();
    Ok(target.managers[choose("a package manager", &manager_labels)?])
}

fn choose(kind: &str, labels: &[String]) -> Result<usize, String> {
    if labels.len() == 1 {
        return Ok(0);
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(format!("Select {kind} explicitly: {}", labels.join("; ")));
    }
    eprintln!("Select {kind}:");
    for (index, label) in labels.iter().enumerate() {
        eprintln!("  {}. {label}", index + 1);
    }
    eprint!("Choice (Enter to cancel): ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    let answer = answer.trim();
    if answer.is_empty() {
        return Err("Selection cancelled.".into());
    }
    answer
        .parse::<usize>()
        .ok()
        .filter(|choice| (1..=labels.len()).contains(choice))
        .map(|choice| choice - 1)
        .ok_or_else(|| {
            format!(
                "Invalid choice. Select a number from 1 to {}.",
                labels.len()
            )
        })
}
