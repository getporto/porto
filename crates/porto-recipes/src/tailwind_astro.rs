use std::{
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
};

use porto_adapters::{
    JS_LOCKFILES,
    add::{Ecosystem, Manager, targets},
};
use porto_core::integration::{IntegrationPlan, Operation, Verification};
use serde_json::Value;

use crate::recipe::{Source, Step, is_exact, satisfies};
const CONFIG: &str = "astro.config.mjs";
const STYLESHEET: &str = "src/styles/global.css";
const LAYOUT: &str = "src/layouts/Layout.astro";
const INDEX: &str = "src/pages/index.astro";
const CSS_IMPORT: &str = r#"@import "tailwindcss";"#;
const ASTRO_IMPORT: &str = "import { defineConfig } from 'astro/config';";
const VITE_PLUGIN: &str = "vite: { plugins: [tailwindcss()] },";
const MAX_FILE_BYTES: u64 = 256 * 1024;

pub(super) fn plan(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let package_json = read_project_file(root, "package.json")?
        .ok_or("Astro detection requires package.json in the selected directory.")?;
    let manifest: Value = serde_json::from_str(&package_json)
        .map_err(|_| "Cannot parse package.json as JSON.".to_owned())?;
    if !manifest.is_object() || manifest.get("workspaces").is_some() {
        return Err("The Astro recipe requires a standalone package.json; workspace roots are not supported.".into());
    }
    if project_file(root, "pnpm-workspace.yaml")?.is_some() {
        return Err("The Astro recipe does not support pnpm workspace roots.".into());
    }
    let astro =
        dependency(&manifest, "astro")?.ok_or("No Astro dependency declared in package.json.")?;
    if !recipe.compatible(astro) {
        return Err(format!(
            "Recipe {} does not support the declared Astro version {astro:?}.",
            recipe.id
        ));
    }
    if recipe.steps.contains(&Step::AstroTailwindVite)
        && dependency(&manifest, "@astrojs/tailwind")?.is_some()
    {
        return Err("Remove or migrate the legacy @astrojs/tailwind integration before planning Tailwind 4.".into());
    }

    for (path, _) in JS_LOCKFILES {
        project_file(root, path)?;
    }
    let candidates = targets(root, Some(Ecosystem::JavaScript), None)?;
    let manager = match &candidates[0].managers[..] {
        [manager] if candidates[0].warning.is_none() => *manager,
        _ => return Err(
            "Cannot choose a JavaScript package manager. Resolve packageManager and lockfile evidence before retrying."
                .into(),
        ),
    };

    let mut operations = Vec::new();
    let mut verification = Vec::new();
    for dev in [false, true] {
        let dependencies: Vec<_> = if dev {
            recipe.dev_dependencies_in_order().collect()
        } else {
            recipe.regular_dependencies_in_order().collect()
        };
        let mut args = manager.add_arguments(dev, false);
        let base_len = args.len();
        let mut exact = false;
        for (package, constraint) in dependencies {
            match dependency(&manifest, package)? {
                None => {
                    exact |= is_exact(constraint);
                    args.push(format!("{package}@{constraint}"));
                }
                Some(version) if satisfies(version, constraint) => {}
                Some(_) => {
                    return Err(format!(
                        "Existing dependency {package} is incompatible with {constraint} in package.json."
                    ));
                }
            }
            verification.push(Verification::DependencyDeclared {
                package: package.into(),
                constraint: constraint.into(),
            });
        }
        if args.len() > base_len {
            if exact {
                let flag = match manager {
                    Manager::Npm | Manager::Pnpm => "--save-exact",
                    _ => "--exact",
                };
                args.insert(1, flag.into());
            }
            operations.push(Operation::NativeInstall {
                executable: manager.executable(),
                args,
            });
        }
    }
    for step in &recipe.steps {
        match step {
            Step::AstroTailwindVite => {
                plan_config(root, &mut operations)?;
                verification.push(file_check(CONFIG, VITE_PLUGIN));
            }
            Step::AstroTailwindStylesheet => {
                plan_stylesheet(root, &mut operations)?;
                verification.push(file_check(STYLESHEET, CSS_IMPORT));
            }
            Step::AstroTailwindEntry => {
                let (entry, import) = plan_entry(root, &mut operations)?;
                verification.push(file_check(entry, &import));
            }
            step if step.is_astro_network_step() => {
                let added = plan_astro_integration(root, *step, &mut operations)?;
                verification.push(file_check(
                    CONFIG,
                    &format!("import {} from '{}';", added.0, added.1),
                ));
                verification.push(file_check(CONFIG, &format!("{}()", added.0)));
            }
            _ => {}
        }
    }

    Ok(IntegrationPlan {
        root: root.into(),
        recipe: recipe.id.clone(),
        recipe_version: recipe.version.clone(),
        recipe_package: recipe.package.clone(),
        recipe_source: source.source,
        recipe_input: source.input,
        presentation: recipe.presentation(),
        framework: "Astro",
        framework_requirement: format!("package.json: {astro}"),
        manager: manager.executable(),
        manifest_before: package_json,
        input_fingerprints: Vec::new(),
        operations,
        verification,
        notes: Vec::new(),
    })
}

pub(super) fn dependency<'a>(manifest: &'a Value, name: &str) -> Result<Option<&'a str>, String> {
    let mut requirement = None;
    for section in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        let Some(dependencies) = manifest.get(section) else {
            continue;
        };
        let dependencies = dependencies
            .as_object()
            .ok_or_else(|| format!("{section} in package.json must be an object."))?;
        if let Some(value) = dependencies.get(name) {
            if requirement.is_some() || !matches!(section, "dependencies" | "devDependencies") {
                return Err(format!(
                    "Dependency {name} has an unsupported declaration in package.json."
                ));
            }
            requirement = Some(value.as_str().ok_or_else(|| {
                format!("Dependency {name} must have a string version in package.json.")
            })?);
        }
    }
    Ok(requirement)
}

fn plan_config(root: &Path, operations: &mut Vec<Operation>) -> Result<(), String> {
    let content = read_config(root)?;
    let mut config = AstroConfig::parse(&content).ok_or_else(|| {
        format!("Unsupported edits in {CONFIG}; review the Astro Tailwind wiring manually.")
    })?;
    if config.tailwind_vite {
        return Ok(());
    }
    config.add_import("tailwindcss", "@tailwindcss/vite");
    config.tailwind_vite = true;
    let rendered = config.render();
    operations.push(Operation::ReplacePrefix {
        path: CONFIG,
        original: content.clone(),
        before: content,
        after: rendered,
    });
    Ok(())
}

fn plan_astro_integration(
    root: &Path,
    step: Step,
    operations: &mut Vec<Operation>,
) -> Result<(&'static str, &'static str), String> {
    let (ident, module, kind) = astro_integration(step);
    let content = read_config(root)?;
    let mut config = AstroConfig::parse(&content).ok_or_else(|| {
        format!("Unsupported edits in {CONFIG}; review the Astro configuration manually.")
    })?;
    match kind {
        AstroAddKind::Integration => {
            if !config.integrations.contains(&ident) {
                config.add_import(ident, module);
                config.integrations.push(ident);
            } else {
                return Ok((ident, module));
            }
        }
        AstroAddKind::Adapter => {
            if let Some(existing) = config.adapter {
                if existing != ident {
                    return Err(format!(
                        "Conflicting Astro adapter {existing} in {CONFIG}; review the deployment adapter manually."
                    ));
                }
                return Ok((ident, module));
            }
            config.add_import(ident, module);
            config.adapter = Some(ident);
        }
        AstroAddKind::Sitemap => {
            if config.site.is_none() {
                return Err(format!(
                    "Configure `site` in {CONFIG} before adding @astrojs/sitemap."
                ));
            }
            if !config.integrations.contains(&ident) {
                config.add_import(ident, module);
                config.integrations.push(ident);
            } else {
                return Ok((ident, module));
            }
        }
    }
    let rendered = config.render();
    operations.push(Operation::ReplacePrefix {
        path: CONFIG,
        original: content.clone(),
        before: content,
        after: rendered,
    });
    Ok((ident, module))
}

fn read_config(root: &Path) -> Result<String, String> {
    for path in [
        "astro.config.js",
        "astro.config.ts",
        "astro.config.cjs",
        "astro.config.mts",
        "astro.config.cts",
    ] {
        if project_file(root, path)?.is_some() {
            return Err(format!(
                "Unsupported Astro configuration file: {path}. Only {CONFIG} is supported."
            ));
        }
    }
    read_project_file(root, CONFIG)?.ok_or_else(|| {
        format!("Missing {CONFIG}; the proof of concept requires an existing starter config.")
    })
}

fn plan_stylesheet(root: &Path, operations: &mut Vec<Operation>) -> Result<(), String> {
    let expected = format!("{CSS_IMPORT}\n");
    match read_project_file(root, STYLESHEET)? {
        Some(content) if content.replace("\r\n", "\n") == expected => Ok(()),
        Some(_) => Err(format!(
            "Conflicting stylesheet: {STYLESHEET} already has other content."
        )),
        None => {
            operations.push(Operation::CreateFile {
                path: STYLESHEET,
                content: expected,
            });
            Ok(())
        }
    }
}

fn plan_entry(
    root: &Path,
    operations: &mut Vec<Operation>,
) -> Result<(&'static str, String), String> {
    let (path, content) = match read_project_file(root, LAYOUT)? {
        Some(content) => (LAYOUT, content),
        None => (
            INDEX,
            read_project_file(root, INDEX)?.ok_or_else(|| {
                format!("No supported Astro entry found. Expected {LAYOUT} or {INDEX}.")
            })?,
        ),
    };
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let import = "import '../styles/global.css';".to_owned();
    let empty_prefix = format!("---{newline}---{newline}");
    let with_import = format!("---{newline}{import}{newline}---{newline}");
    let before = if content.starts_with(&with_import) {
        return Ok((path, import));
    } else if content.starts_with(&empty_prefix) {
        empty_prefix
    } else if content.trim_start().starts_with('<') {
        String::new()
    } else {
        return Err(format!(
            "Unsupported frontmatter in {path}; import ../styles/global.css manually."
        ));
    };
    operations.push(Operation::ReplacePrefix {
        path,
        original: content,
        before,
        after: with_import,
    });
    Ok((path, import))
}

fn file_check(path: &'static str, text: &str) -> Verification {
    Verification::FileContains {
        path,
        text: text.into(),
    }
}

fn is_symlink_or_reparse_point(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.is_symlink()
}

// Callers supply only fixed, relative paths from the built-in recipe.
pub(super) fn project_file(root: &Path, path: &str) -> Result<Option<PathBuf>, String> {
    scoped_path(root, Path::new(path), false)
}

pub(super) fn scoped_path(
    root: &Path,
    path: &Path,
    directory: bool,
) -> Result<Option<PathBuf>, String> {
    let display = path.display();
    let mut current = root.to_path_buf();
    let components = path.components();
    let count = components.clone().count();
    for (index, component) in components.enumerate() {
        let std::path::Component::Normal(name) = component else {
            return Err(format!("Invalid project path: {display}."));
        };
        current.push(name);
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("Cannot inspect {display}: {error}")),
        };
        if is_symlink_or_reparse_point(&metadata) {
            return Err(format!("Cannot use a symlink or reparse point: {display}."));
        }
        let expected_type = if index + 1 == count && !directory {
            metadata.is_file()
        } else {
            metadata.is_dir()
        };
        if !expected_type {
            return Err(format!("Unexpected file type while inspecting {display}."));
        }
    }
    Ok(Some(current))
}

pub(super) fn read_project_file(root: &Path, path: &str) -> Result<Option<String>, String> {
    read_project_file_with_limit(root, path, MAX_FILE_BYTES)
}

pub(super) fn read_project_file_with_limit(
    root: &Path,
    path: &str,
    limit: u64,
) -> Result<Option<String>, String> {
    let Some(file) = project_file(root, path)? else {
        return Ok(None);
    };
    let mut contents = String::new();
    File::open(file)
        .and_then(|file| file.take(limit + 1).read_to_string(&mut contents))
        .map_err(|error| format!("Cannot read {path}: {error}"))?;
    if contents.len() as u64 > limit {
        return Err(format!(
            "Cannot plan with {path}: file exceeds {limit} bytes."
        ));
    }
    Ok(Some(contents))
}

// ---------------------------------------------------------------------------
// Supported Astro configuration subset
// ---------------------------------------------------------------------------

const KNOWN_IMPORTS: &[(&str, &str)] = &[
    ("tailwindcss", "@tailwindcss/vite"),
    ("react", "@astrojs/react"),
    ("vue", "@astrojs/vue"),
    ("svelte", "@astrojs/svelte"),
    ("solid", "@astrojs/solid-js"),
    ("preact", "@astrojs/preact"),
    ("alpinejs", "@astrojs/alpinejs"),
    ("mdx", "@astrojs/mdx"),
    ("markdoc", "@astrojs/markdoc"),
    ("lit", "@astrojs/lit"),
    ("partytown", "@astrojs/partytown"),
    ("cloudflare", "@astrojs/cloudflare"),
    ("netlify", "@astrojs/netlify"),
    ("vercel", "@astrojs/vercel"),
    ("node", "@astrojs/node"),
    ("sitemap", "@astrojs/sitemap"),
];

#[derive(Clone, Copy)]
enum AstroAddKind {
    Integration,
    Adapter,
    Sitemap,
}

fn astro_integration(step: Step) -> (&'static str, &'static str, AstroAddKind) {
    match step {
        Step::AstroReact => ("react", "@astrojs/react", AstroAddKind::Integration),
        Step::AstroVue => ("vue", "@astrojs/vue", AstroAddKind::Integration),
        Step::AstroSvelte => ("svelte", "@astrojs/svelte", AstroAddKind::Integration),
        Step::AstroSolidJs => ("solid", "@astrojs/solid-js", AstroAddKind::Integration),
        Step::AstroPreact => ("preact", "@astrojs/preact", AstroAddKind::Integration),
        Step::AstroAlpinejs => ("alpinejs", "@astrojs/alpinejs", AstroAddKind::Integration),
        Step::AstroMdx => ("mdx", "@astrojs/mdx", AstroAddKind::Integration),
        Step::AstroMarkdoc => ("markdoc", "@astrojs/markdoc", AstroAddKind::Integration),
        Step::AstroLit => ("lit", "@astrojs/lit", AstroAddKind::Integration),
        Step::AstroPartytown => ("partytown", "@astrojs/partytown", AstroAddKind::Integration),
        Step::AstroCloudflare => ("cloudflare", "@astrojs/cloudflare", AstroAddKind::Adapter),
        Step::AstroNetlify => ("netlify", "@astrojs/netlify", AstroAddKind::Adapter),
        Step::AstroVercel => ("vercel", "@astrojs/vercel", AstroAddKind::Adapter),
        Step::AstroNode => ("node", "@astrojs/node", AstroAddKind::Adapter),
        Step::AstroSitemap => ("sitemap", "@astrojs/sitemap", AstroAddKind::Sitemap),
        _ => unreachable!("only Astro integration steps reach mapping"),
    }
}

struct AstroConfig {
    ts_check: bool,
    comment: bool,
    crlf: bool,
    imports: Vec<(&'static str, &'static str)>,
    tailwind_vite: bool,
    integrations: Vec<&'static str>,
    adapter: Option<&'static str>,
    site: Option<String>,
}

impl AstroConfig {
    fn parse(content: &str) -> Option<Self> {
        let crlf = content.contains("\r\n");
        let normalized = content.replace("\r\n", "\n");
        let body = normalized.strip_suffix('\n')?;
        let lines: Vec<&str> = body.split('\n').collect();
        let mut index = 0;
        let ts_check = lines.get(index).copied() == Some("// @ts-check");
        if ts_check {
            index += 1;
        }
        if lines.get(index).copied() != Some(ASTRO_IMPORT) {
            return None;
        }
        index += 1;
        let mut config = Self {
            ts_check,
            comment: false,
            crlf,
            imports: Vec::new(),
            tailwind_vite: false,
            integrations: Vec::new(),
            adapter: None,
            site: None,
        };
        while let Some(line) = lines.get(index).copied() {
            if let Some((ident, module)) = parse_import(line) {
                let (expected_ident, _) = KNOWN_IMPORTS
                    .iter()
                    .find(|(_, module_name)| *module_name == module)?;
                if *expected_ident != ident || config.imports.iter().any(|(name, _)| *name == ident)
                {
                    return None;
                }
                config.imports.push((ident, module));
                index += 1;
            } else {
                break;
            }
        }
        if lines.get(index).copied() != Some("") {
            return None;
        }
        index += 1;
        if lines.get(index).copied() == Some("// https://astro.build/config") {
            config.comment = true;
            index += 1;
        }
        match lines.get(index).copied()? {
            "export default defineConfig({});" => {
                if index + 1 != lines.len() {
                    return None;
                }
                if !config.imports.is_empty() {
                    return None;
                }
                return Some(config);
            }
            "export default defineConfig({" => index += 1,
            _ => return None,
        }
        loop {
            let line = lines.get(index).copied()?;
            if line == "});" {
                if index + 1 != lines.len() {
                    return None;
                }
                break;
            }
            if line == "  vite: { plugins: [tailwindcss()] }," {
                if config.tailwind_vite {
                    return None;
                }
                config.tailwind_vite = true;
            } else if let Some(rest) = line
                .strip_prefix("  integrations: [")
                .and_then(|value| value.strip_suffix("],"))
            {
                if !config.integrations.is_empty() || rest.is_empty() {
                    return None;
                }
                for call in rest.split(", ") {
                    let call = call.strip_suffix("()")?;
                    let ident = KNOWN_IMPORTS
                        .iter()
                        .find(|(name, _)| *name == call)
                        .map(|(name, _)| *name)?;
                    if config.integrations.contains(&ident) {
                        return None;
                    }
                    config.integrations.push(ident);
                }
            } else if let Some(rest) = line
                .strip_prefix("  adapter: ")
                .and_then(|value| value.strip_suffix(','))
            {
                let ident = match rest {
                    "cloudflare()" => "cloudflare",
                    "netlify()" => "netlify",
                    "vercel()" => "vercel",
                    "node({ mode: 'standalone' })" => "node",
                    _ => return None,
                };
                if config.adapter.is_some() {
                    return None;
                }
                config.adapter = Some(ident);
            } else if line.starts_with("  site: ") {
                let rest = line
                    .strip_prefix("  site: ")
                    .and_then(|value| value.strip_suffix(','))?;
                if config.site.is_some()
                    || rest.len() < 2
                    || !((rest.starts_with('\'') && rest.ends_with('\''))
                        || (rest.starts_with('"') && rest.ends_with('"')))
                    || rest.chars().any(char::is_control)
                {
                    return None;
                }
                config.site = Some(rest.to_owned());
            } else {
                return None;
            }
            index += 1;
        }
        for (ident, _) in &config.imports {
            let used = if *ident == "tailwindcss" {
                config.tailwind_vite
            } else {
                config.integrations.contains(ident) || config.adapter == Some(*ident)
            };
            if !used {
                return None;
            }
        }
        for ident in config.integrations.iter().copied().chain(config.adapter) {
            if !config.imports.iter().any(|(name, _)| *name == ident) {
                return None;
            }
        }
        if config.tailwind_vite
            && !config
                .imports
                .iter()
                .any(|(name, _)| *name == "tailwindcss")
        {
            return None;
        }
        Some(config)
    }

    fn add_import(&mut self, ident: &'static str, module: &'static str) {
        if !self.imports.iter().any(|(name, _)| *name == ident) {
            self.imports.push((ident, module));
        }
    }

    fn render(&self) -> String {
        let mut lines = Vec::new();
        if self.ts_check {
            lines.push("// @ts-check".to_owned());
        }
        lines.push(ASTRO_IMPORT.to_owned());
        for (ident, module) in &self.imports {
            lines.push(format!("import {ident} from '{module}';"));
        }
        lines.push(String::new());
        if self.comment {
            lines.push("// https://astro.build/config".to_owned());
        }
        let mut properties = Vec::new();
        if let Some(site) = &self.site {
            properties.push(format!("  site: {site},"));
        }
        if self.tailwind_vite {
            properties.push(format!("  {VITE_PLUGIN}"));
        }
        if !self.integrations.is_empty() {
            let calls: Vec<String> = self
                .integrations
                .iter()
                .map(|ident| format!("{ident}()"))
                .collect();
            properties.push(format!("  integrations: [{}],", calls.join(", ")));
        }
        if let Some(adapter) = self.adapter {
            let call = match adapter {
                "node" => "node({ mode: 'standalone' })".to_owned(),
                other => format!("{other}()"),
            };
            properties.push(format!("  adapter: {call},"));
        }
        if properties.is_empty() {
            lines.push("export default defineConfig({});".to_owned());
        } else {
            lines.push("export default defineConfig({".to_owned());
            lines.extend(properties);
            lines.push("});".to_owned());
        }
        let mut rendered = lines.join("\n");
        rendered.push('\n');
        if self.crlf {
            rendered = rendered.replace('\n', "\r\n");
        }
        rendered
    }
}

fn parse_import(line: &str) -> Option<(&'static str, &'static str)> {
    let rest = line.strip_prefix("import ")?;
    let (ident, module) = rest.split_once(" from '")?;
    let module = module.strip_suffix("';")?;
    let known = KNOWN_IMPORTS
        .iter()
        .find(|(name, module_name)| *name == ident && *module_name == module)?;
    Some(*known)
}
