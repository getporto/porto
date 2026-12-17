//! Recipes produce integration plans and apply approved operations.

use std::path::Path;

use porto_core::integration::{IntegrationPlan, RecipeSource};

mod execution;
pub mod filament_laravel;
pub mod install_only;
pub mod nextjs;
mod recipe;
pub mod registry;
mod tailwind_astro;

pub use execution::apply;
pub use recipe::{RecipeSummary, preferred_frameworks};
pub use registry::CatalogRecipe;

pub fn plan(root: &Path, package: &str) -> Result<IntegrationPlan, String> {
    plan_with_recipe(root, package, None)
}

pub fn plan_with_recipe(
    root: &Path,
    package: &str,
    file: Option<&Path>,
) -> Result<IntegrationPlan, String> {
    plan_source(root, recipe::select(package, file, root)?)
}

pub fn plan_with_content(
    root: &Path,
    package: &str,
    content: &str,
) -> Result<IntegrationPlan, String> {
    let source = recipe::from_remote(content.into())?;
    if !source.recipe.matches(package) {
        return Err(format!(
            "Recipe {} targets {}, not {package:?}.",
            source.recipe.id, source.recipe.package
        ));
    }
    plan_source(root, source)
}

pub fn inspect_recipe_content(input: &str) -> Result<RecipeSummary, String> {
    recipe::inspect_content(input)
}

pub struct Validation {
    pub id: String,
    pub version: String,
    pub plan: Option<IntegrationPlan>,
}

pub fn validate(file: &Path, fixture: Option<&Path>) -> Result<Validation, String> {
    let source = recipe::load_file(file)?;
    let id = source.recipe.id.clone();
    let version = source.recipe.version.clone();
    let plan = fixture.map(|root| plan_source(root, source)).transpose()?;
    Ok(Validation { id, version, plan })
}

fn plan_source(root: &Path, source: recipe::Source) -> Result<IntegrationPlan, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("Cannot resolve project directory: {error}"))?;
    if !root.is_dir() {
        return Err("The project root must be a directory.".into());
    }
    match source.recipe.framework {
        recipe::Framework::Astro => tailwind_astro::plan(&root, source),
        recipe::Framework::LaravelPhp => filament_laravel::plan(&root, source),
        recipe::Framework::NextjsAppRouter => nextjs::plan(&root, source),
        recipe::Framework::Express
        | recipe::Framework::Nestjs
        | recipe::Framework::Fastify
        | recipe::Framework::Axum
        | recipe::Framework::ActixWeb
        | recipe::Framework::Rocket
        | recipe::Framework::Warp
        | recipe::Framework::Poem
        | recipe::Framework::Gin
        | recipe::Framework::Echo
        | recipe::Framework::Fiber
        | recipe::Framework::Chi
        | recipe::Framework::GorillaMux => install_only::plan(&root, source),
    }
}

fn replan(approved: &IntegrationPlan) -> Result<IntegrationPlan, String> {
    match &approved.recipe_source {
        RecipeSource::Bundled => plan_with_recipe(&approved.root, &approved.recipe_package, None),
        RecipeSource::Local(path) => {
            plan_with_recipe(&approved.root, &approved.recipe_package, Some(path))
        }
        RecipeSource::Remote => {
            let source = recipe::from_remote(approved.recipe_input.clone())?;
            if !source.recipe.matches(&approved.recipe_package) {
                return Err(
                    "Approved remote recipe no longer targets the selected package.".into(),
                );
            }
            plan_source(&approved.root, source)
        }
    }
}
