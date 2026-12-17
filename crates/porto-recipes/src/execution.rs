use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use porto_core::integration::{IntegrationPlan, Operation};

use crate::{
    replan,
    tailwind_astro::{project_file, read_project_file, scoped_path},
};

/// Rebuild the approved plan before running any tool or editing files.
pub fn apply(approved: &IntegrationPlan) -> Result<Vec<&'static str>, String> {
    let root = &approved.root;
    let current =
        replan(approved).map_err(|error| format!("Cannot revalidate the plan: {error}"))?;
    if current != *approved {
        return Err("The project changed after preview. Run the integration again.".into());
    }

    let mut edits = current.operations.clone();
    let mut native_ran = false;
    while let Some(Operation::NativeInstall { executable, args }) = edits.first() {
        let (executable, args) = (*executable, args.clone());
        let rest = edits[1..].to_vec();
        let status = Command::new(executable)
            .args(&args)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| {
                format!("Could not start {executable}: {error}. No recipe files were edited.")
            })?;
        if !status.success() {
            return Err(format!(
                "{executable} failed ({status}). No recipe files were edited. Inspect native changes and retry or run the previewed command directly for diagnostics."
            ));
        }
        native_ran = true;
        let updated = replan(approved).map_err(|error| {
            format!("Native install completed, but revalidation failed: {error} No recipe files were edited.")
        })?;
        if updated.recipe_input != current.recipe_input
            || updated.manager != current.manager
            || updated.framework_requirement != current.framework_requirement
            || updated.verification != current.verification
            || updated.input_fingerprints != current.input_fingerprints
            || updated.operations != rest
        {
            return Err("Native install completed, but dependencies or file preconditions no longer match the approved plan. No recipe files were edited. Review the project and run the integration again.".into());
        }
        edits = updated.operations;
    }

    let mut completed = Vec::new();
    for edit in &edits {
        let path = write_edit(root, edit)
            .map_err(|error| recovery_message(&completed, native_ran, &error))?;
        completed.push(path);
    }

    // The recipe recognizes the supported dependency declarations and exact wiring.
    // An empty new plan verifies those postconditions without executing project code.
    let verified = replan(approved).and_then(|remaining| {
        if remaining.recipe_input == approved.recipe_input && remaining.operations.is_empty() {
            Ok(())
        } else {
            Err("Verification found unapplied operations.".into())
        }
    });
    verified.map_err(|error| recovery_message(&completed, native_ran, &error))?;
    Ok(completed)
}

fn recovery_message(completed: &[&str], native_ran: bool, error: &str) -> String {
    let files = if completed.is_empty() {
        "none".into()
    } else {
        completed.join(", ")
    };
    format!(
        "{error} Native install: {}. Completed recipe file edits: {files}. Review changes and re-run with --dry-run before retrying.",
        if native_ran { "completed" } else { "not run" },
    )
}

pub(crate) fn write_edit(root: &Path, operation: &Operation) -> Result<&'static str, String> {
    let (path, original, content) = match operation {
        Operation::CreateFile { path, content } => (*path, None, content.clone()),
        Operation::ReplacePrefix {
            path,
            original,
            before,
            after,
        } => {
            let rest = original
                .strip_prefix(before)
                .ok_or("Invalid planned file prefix.")?;
            (*path, Some(original.as_str()), format!("{after}{rest}"))
        }
        Operation::AppendFile {
            path,
            original,
            appended,
        } => (
            *path,
            Some(original.as_str()),
            format!("{original}{appended}"),
        ),
        Operation::NativeInstall { .. }
        | Operation::Artisan(_)
        | Operation::PrismaGenerate { .. }
        | Operation::DashildInit { .. }
        | Operation::PrismaMigrateDeploy { .. } => {
            return Err("Unexpected command operation during the file edit phase.".into());
        }
    };
    check_content(root, path, original)?;

    let parent = Path::new(path)
        .parent()
        .ok_or("Missing project path parent.")?;
    if scoped_path(root, parent, true)?.is_none() {
        // The built-in recipe may create src/styles; its parent must already exist.
        fs::create_dir(root.join(parent))
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    let parent = scoped_path(root, parent, true)?.ok_or("Project file parent disappeared.")?;
    let destination = root.join(path);
    let permissions = project_file(root, path)?
        .map(fs::metadata)
        .transpose()
        .map_err(|error| format!("Cannot inspect permissions for {path}: {error}"))?
        .map(|metadata| metadata.permissions());

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = parent.join(format!(
        ".porto-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if permissions.is_some() {
        use std::os::unix::fs::OpenOptionsExt;
        // The temporary copy of an existing file can contain private project content.
        options.mode(0o600);
    }
    let mut file = options
        .open(&temporary)
        .map_err(|error| format!("Cannot stage {path}: {error}"))?;
    let staged = (|| -> io::Result<()> {
        file.write_all(content.as_bytes())?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        file.sync_all()
    })();
    drop(file);
    let result = staged
        .map_err(|error| format!("Cannot stage {path}: {error}"))
        .and_then(|()| check_content(root, path, original))
        .and_then(|()| {
            if original.is_some() {
                fs::rename(&temporary, &destination)
            } else {
                // Link rather than rename so a newly created destination is never overwritten.
                fs::hard_link(&temporary, &destination)
            }
            .map_err(|error| format!("Cannot write {path}: {error}"))
        });
    if let Err(error) = fs::remove_file(&temporary) {
        if error.kind() != io::ErrorKind::NotFound {
            return Err(format!(
                "Temporary file for {path} could not be removed (the destination may have been written): {error}"
            ));
        }
    }
    result.map(|()| path)
}

fn check_content(root: &Path, path: &str, original: Option<&str>) -> Result<(), String> {
    if read_project_file(root, path)?.as_deref() != original {
        return Err(format!("{path} changed after preview."));
    }
    Ok(())
}
