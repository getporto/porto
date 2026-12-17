use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{RecipeSummary, recipe};

const INDEX_SCHEMA: u32 = 1;
const MAX_INDEX_BYTES: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 1024;

pub struct CatalogRecipe {
    pub path: String,
    pub summary: RecipeSummary,
    pub content: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    schema: u32,
    recipes: Vec<IndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    pub id: String,
    pub version: String,
    pub package: String,
    pub aliases: Vec<String>,
    pub framework: String,
    pub path: String,
    pub sha256: String,
}

impl Index {
    pub fn entries(&self) -> &[IndexEntry] {
        &self.recipes
    }

    fn parse(input: &str) -> Result<Self, String> {
        let index: Self = serde_json::from_str(input)
            .map_err(|error| format!("Invalid recipe index JSON: {error}"))?;
        index.validate()?;
        Ok(index)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema != INDEX_SCHEMA {
            return Err("Unsupported recipe index schema; expected 1.".into());
        }
        if self.recipes.len() > MAX_ENTRIES {
            return Err(format!("Recipe index exceeds {MAX_ENTRIES} entries."));
        }
        let mut ids = BTreeMap::new();
        for entry in &self.recipes {
            if entry.id.is_empty()
                || entry.version.is_empty()
                || entry.package.is_empty()
                || !matches!(
                    entry.framework.as_str(),
                    "astro"
                        | "laravel_php"
                        | "nextjs_app_router"
                        | "express"
                        | "nestjs"
                        | "fastify"
                        | "axum"
                        | "actix_web"
                        | "rocket"
                        | "warp"
                        | "poem"
                        | "gin"
                        | "echo"
                        | "fiber"
                        | "chi"
                        | "gorilla_mux"
                )
                || entry.sha256.len() != 64
                || !entry
                    .sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
                || !safe_relative_path(&entry.path)
            {
                return Err(format!("Invalid recipe index entry: {:?}.", entry.id));
            }
            if ids.insert(entry.id.as_str(), ()).is_some() {
                return Err(format!("Duplicate recipe ID in index: {}.", entry.id));
            }
        }
        Ok(())
    }
}

fn safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

pub fn built_in() -> Result<Index, String> {
    Index::parse(include_str!("../../../recipes/index.json"))
}

pub fn load(path: &Path) -> Result<Index, String> {
    let path = if path.is_dir() {
        path.join("index.json")
    } else {
        path.to_path_buf()
    };
    let metadata = path
        .metadata()
        .map_err(|error| format!("Cannot inspect recipe index {}: {error}", path.display()))?;
    if !metadata.is_file() || metadata.len() > MAX_INDEX_BYTES {
        return Err(format!(
            "Recipe index must be a regular file of at most {MAX_INDEX_BYTES} bytes."
        ));
    }
    let mut input = String::new();
    File::open(&path)
        .and_then(|file| file.take(MAX_INDEX_BYTES + 1).read_to_string(&mut input))
        .map_err(|error| format!("Cannot read recipe index: {error}"))?;
    if input.len() as u64 > MAX_INDEX_BYTES {
        return Err(format!("Recipe index exceeds {MAX_INDEX_BYTES} bytes."));
    }
    Index::parse(&input)
}

pub fn catalog(recipes_dir: &Path) -> Result<Vec<CatalogRecipe>, String> {
    let root = recipes_dir.canonicalize().map_err(|error| {
        format!(
            "Cannot resolve recipe directory {}: {error}",
            recipes_dir.display()
        )
    })?;
    if !root.is_dir() {
        return Err("Recipe directory must be a directory.".into());
    }
    let mut files = Vec::new();
    collect_recipe_files(&root, &root, &mut files)?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
        .into_iter()
        .map(|(path, absolute)| {
            let source = recipe::load_file(&absolute)?;
            Ok(CatalogRecipe {
                path,
                summary: crate::RecipeSummary {
                    id: source.recipe.id.clone(),
                    version: source.recipe.version.clone(),
                    package: source.recipe.package.clone(),
                    aliases: source.recipe.aliases(),
                    framework: source.recipe.framework_name().into(),
                },
                content: source.input,
            })
        })
        .collect()
}

pub fn generate(recipes_dir: &Path) -> Result<String, String> {
    let entries = catalog(recipes_dir)?
        .into_iter()
        .map(|recipe| IndexEntry {
            id: recipe.summary.id,
            version: recipe.summary.version,
            package: recipe.summary.package,
            aliases: recipe.summary.aliases,
            framework: recipe.summary.framework,
            path: recipe.path,
            sha256: hex_digest(recipe.content.as_bytes()),
        })
        .collect();
    let mut index = Index {
        schema: INDEX_SCHEMA,
        recipes: entries,
    };
    index.recipes.sort_by(|left, right| left.id.cmp(&right.id));
    index.validate()?;
    let mut output = serde_json::to_string_pretty(&index)
        .map_err(|error| format!("Cannot serialize recipe index: {error}"))?;
    output.push('\n');
    Ok(output)
}

fn collect_recipe_files(
    root: &Path,
    directory: &Path,
    output: &mut Vec<(String, std::path::PathBuf)>,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .map_err(|error| format!("Cannot read recipe directory: {error}"))?
        .collect::<Result<_, _>>()
        .map_err(|error| format!("Cannot inspect recipe directory: {error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Cannot inspect recipe path: {error}"))?;
        if file_type.is_symlink() {
            return Err("Cannot index symlinked recipe files or directories.".into());
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_recipe_files(root, &path, output)?;
        } else if file_type.is_file() && entry.file_name() == "recipe.json" {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| "Recipe path escaped the catalog directory.".to_owned())?;
            let components = relative
                .components()
                .map(|component| match component {
                    Component::Normal(part) => part.to_str().map(str::to_owned),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or("Recipe paths must be valid UTF-8 relative paths.")?;
            output.push((components.join("/"), path));
        }
    }
    Ok(())
}

pub fn hex_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn search<'a>(index: &'a Index, query: &str) -> Vec<&'a IndexEntry> {
    let query = query.to_lowercase();
    index
        .recipes
        .iter()
        .filter(|entry| {
            entry.id.to_lowercase().contains(&query)
                || entry.package.to_lowercase().contains(&query)
                || entry.framework.contains(&query)
                || entry.aliases.iter().any(|alias| alias.contains(&query))
        })
        .collect()
}
