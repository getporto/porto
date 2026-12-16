use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

use porto_adapters::add::{AddPlan, Manager};
use porto_core::integration::{RecipeColor, RecipePresentation, RecipeSource};
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};

type Version = [u32; 3];
const MAX_RECIPE_BYTES: u64 = 32 * 1024;
const BUILT_INS: &[&str] = &[
    include_str!("../../../recipes/official/tailwindcss-astro/recipe.json"),
    include_str!("../../../recipes/official/filament-laravel-php/recipe.json"),
];

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Framework {
    Astro,
    LaravelPhp,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Step {
    InstallDependencies,
    AstroTailwindVite,
    AstroTailwindStylesheet,
    AstroTailwindEntry,
    FilamentInstallPanel,
    LaravelMigrate,
    FilamentCreateUser,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Compatibility {
    min: String,
    before: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    schema: u32,
    pub id: String,
    pub version: String,
    pub package: String,
    #[serde(default)]
    aliases: Vec<String>,
    pub framework: Framework,
    compatibility: Compatibility,
    #[serde(deserialize_with = "unique_dependencies")]
    pub dependencies: BTreeMap<String, String>,
    pub steps: Vec<Step>,
    #[serde(default)]
    presentation: Option<Presentation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    title: String,
    color: Option<Color>,
    #[serde(default)]
    art: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Color {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

pub(super) struct Source {
    pub source: RecipeSource,
    pub input: String,
    pub recipe: Recipe,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeSummary {
    pub id: String,
    pub version: String,
    pub package: String,
    pub aliases: Vec<String>,
    pub framework: String,
}

pub(super) fn select(package: &str, path: Option<&Path>) -> Result<Source, String> {
    if let Some(path) = path {
        let source = load_file(path)?;
        return if source.recipe.matches(package) {
            Ok(source)
        } else {
            Err(format!(
                "Recipe {} targets {}, not {package:?}.",
                source.recipe.id, source.recipe.package
            ))
        };
    }

    let mut selected = None;
    for input in BUILT_INS {
        let recipe = Recipe::parse(input)?;
        if recipe.matches(package) {
            if selected.is_some() {
                return Err("Multiple built-in recipes match. Select a file with --recipe.".into());
            }
            selected = Some(Source {
                source: RecipeSource::Bundled,
                input: (*input).into(),
                recipe,
            });
        }
    }
    selected.ok_or_else(|| {
        format!(
            "No built-in integration recipe for {package:?}. Specify a local recipe with --recipe."
        )
    })
}

pub(super) fn load_file(path: &Path) -> Result<Source, String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot resolve recipe {}: {error}", path.display()))?;
    let metadata = path
        .metadata()
        .map_err(|error| format!("Cannot inspect recipe: {error}"))?;
    if !metadata.is_file() || metadata.len() > MAX_RECIPE_BYTES {
        return Err(format!(
            "Recipe must be a regular file of at most {MAX_RECIPE_BYTES} bytes."
        ));
    }
    let mut input = String::new();
    File::open(&path)
        .and_then(|file| file.take(MAX_RECIPE_BYTES + 1).read_to_string(&mut input))
        .map_err(|error| format!("Cannot read recipe: {error}"))?;
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    let recipe = Recipe::parse(&input)?;
    Ok(Source {
        source: RecipeSource::Local(path),
        input,
        recipe,
    })
}

pub(super) fn from_remote(input: String) -> Result<Source, String> {
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Remote recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    let recipe = Recipe::parse(&input)?;
    Ok(Source {
        source: RecipeSource::Remote,
        input,
        recipe,
    })
}

pub(super) fn inspect_content(input: &str) -> Result<RecipeSummary, String> {
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    Ok(Recipe::parse(input)?.summary())
}

impl Recipe {
    fn summary(&self) -> RecipeSummary {
        RecipeSummary {
            id: self.id.clone(),
            version: self.version.clone(),
            package: self.package.clone(),
            aliases: self.aliases(),
            framework: self.framework_name().into(),
        }
    }

    pub fn aliases(&self) -> Vec<String> {
        self.aliases.clone()
    }

    pub fn framework_name(&self) -> &'static str {
        match self.framework {
            Framework::Astro => "astro",
            Framework::LaravelPhp => "laravel_php",
        }
    }

    pub fn dependencies_in_order(&self) -> impl Iterator<Item = (&str, &str)> {
        std::iter::once((
            self.package.as_str(),
            self.dependencies[&self.package].as_str(),
        ))
        .chain(
            self.dependencies
                .iter()
                .filter(|(name, _)| *name != &self.package)
                .map(|(name, version)| (name.as_str(), version.as_str())),
        )
    }

    pub(super) fn parse(input: &str) -> Result<Self, String> {
        let recipe: Self =
            serde_json::from_str(input).map_err(|error| format!("Invalid recipe JSON: {error}"))?;
        recipe.validate()?;
        Ok(recipe)
    }

    pub(super) fn matches(&self, package: &str) -> bool {
        self.package == package || self.aliases.iter().any(|alias| alias == package)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema != 1 {
            return Err("Unsupported recipe schema; expected 1.".into());
        }
        let id_parts: Vec<_> = self.id.split('/').collect();
        if !(2..=3).contains(&id_parts.len())
            || !id_parts.iter().all(|part| is_slug(part))
            || exact_version(&self.version).is_none()
        {
            return Err(
                "Use a namespaced recipe ID and a stable three-component recipe version.".into(),
            );
        }
        if self.aliases.len() > 8
            || self.aliases.iter().enumerate().any(|(index, alias)| {
                !is_slug(alias) || alias == &self.package || self.aliases[..index].contains(alias)
            })
        {
            return Err("Recipe aliases must be distinct lowercase slugs.".into());
        }
        let (Some(min), Some(before)) = (
            exact_version(&self.compatibility.min),
            exact_version(&self.compatibility.before),
        ) else {
            return Err("Compatibility bounds must be stable three-component versions.".into());
        };
        if min >= before {
            return Err("Compatibility min must precede before.".into());
        }
        if self.dependencies.len() > 32 || !self.dependencies.contains_key(&self.package) {
            return Err(
                "Declare the canonical recipe package among at most 32 dependencies.".into(),
            );
        }
        let manager = match self.framework {
            Framework::Astro => Manager::Npm,
            Framework::LaravelPhp => Manager::Composer,
        };
        for (name, version) in &self.dependencies {
            if !AddPlan::new(Path::new("."), manager, name).is_ok_and(|plan| plan.args()[1] == name)
                || name.strip_prefix('@').unwrap_or(name).contains('@')
                || bounds(version).is_none()
            {
                return Err(format!(
                    "Use a canonical registry name and an exact version or caret constraint for dependency {name:?}."
                ));
            }
        }
        if self.steps.first() != Some(&Step::InstallDependencies)
            || self.steps.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(
                "Start with install_dependencies and list each step once in schema order.".into(),
            );
        }
        let extra = &self.steps[1..];
        match self.framework {
            Framework::Astro if !extra.is_empty() => {
                if extra
                    != [
                        Step::AstroTailwindVite,
                        Step::AstroTailwindStylesheet,
                        Step::AstroTailwindEntry,
                    ]
                    || !self.dependency_major("tailwindcss", 4)
                    || !self.dependency_major("@tailwindcss/vite", 4)
                    || min < [5, 2, 0]
                    || before > [8, 0, 0]
                {
                    return Err("Astro wiring requires the three Tailwind steps, both Tailwind 4 dependencies, and compatibility within Astro 5.2–7.x.".into());
                }
            }
            Framework::LaravelPhp
                if !extra.is_empty()
                    && (extra.iter().any(|step| *step < Step::FilamentInstallPanel)
                        || !self.dependency_major("filament/filament", 5)
                        || min < [11, 28, 0]
                        || before > [14, 0, 0]) =>
            {
                return Err("Laravel Artisan steps require Filament 5 and compatibility within Laravel 11.28–13.x.".into());
            }
            _ => {}
        }
        if let Some(presentation) = &self.presentation {
            if presentation.title.trim().is_empty()
                || !printable_ascii(&presentation.title, 64)
                || presentation.art.len() > 8
                || !presentation
                    .art
                    .iter()
                    .all(|line| printable_ascii(line, 72))
            {
                return Err("Presentation requires a printable ASCII title (64 bytes max) and up to 8 printable ASCII art lines (72 bytes each).".into());
            }
        }
        Ok(())
    }

    fn dependency_major(&self, package: &str, major: u32) -> bool {
        self.dependencies
            .get(package)
            .and_then(|constraint| bounds(constraint))
            .is_some_and(|(lo, hi)| lo[0] == major && hi <= [major + 1, 0, 0])
    }

    pub fn compatible(&self, observed: &str) -> bool {
        let (Some(min), Some(before)) = (
            exact_version(&self.compatibility.min),
            exact_version(&self.compatibility.before),
        ) else {
            return false;
        };
        bounds(observed).is_some_and(|(lo, hi)| min <= lo && hi <= before)
    }

    pub fn presentation(&self) -> Option<RecipePresentation> {
        self.presentation
            .as_ref()
            .map(|presentation| RecipePresentation {
                title: presentation.title.clone(),
                art: presentation.art.clone(),
                color: presentation.color.map(|color| match color {
                    Color::Red => RecipeColor::Red,
                    Color::Green => RecipeColor::Green,
                    Color::Yellow => RecipeColor::Yellow,
                    Color::Blue => RecipeColor::Blue,
                    Color::Magenta => RecipeColor::Magenta,
                    Color::Cyan => RecipeColor::Cyan,
                }),
            })
    }
}

fn printable_ascii(text: &str, max: usize) -> bool {
    text.len() <= max && text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

pub(super) fn is_exact(value: &str) -> bool {
    exact_version(value).is_some()
}

pub(super) fn satisfies(observed: &str, wanted: &str) -> bool {
    match (bounds(observed), bounds(wanted)) {
        (Some((a, b)), Some((min, max))) => min <= a && b <= max,
        _ => false,
    }
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn exact_version(value: &str) -> Option<Version> {
    let (version, count) = parse_version(value)?;
    (count == 3).then_some(version)
}

fn parse_version(value: &str) -> Option<(Version, usize)> {
    let mut version = [0; 3];
    let mut count = 0;
    for (index, part) in value.split('.').enumerate() {
        if part.is_empty()
            || (part.starts_with('0') && part.len() > 1)
            || !part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        *version.get_mut(index)? = part.parse().ok()?;
        count += 1;
    }
    Some((version, count))
}

// For stable versions only. Exact versions use the next patch as an exclusive bound.
fn bounds(value: &str) -> Option<(Version, Version)> {
    let caret = value.starts_with('^');
    let (lo, count) = parse_version(value.strip_prefix('^').unwrap_or(value))?;
    let digit = if caret || count < 3 {
        lo.iter()
            .position(|part| *part != 0)
            .unwrap_or(count - 1)
            .min(count - 1)
    } else {
        2
    };
    // Bare partials are wildcard versions, e.g. 4.1 means [4.1, 4.2).
    let digit = if !caret && count < 3 {
        count - 1
    } else {
        digit
    };
    let mut hi = lo;
    hi[digit] = hi[digit].checked_add(1)?;
    hi[digit + 1..].fill(0);
    Some((lo, hi))
}

fn unique_dependencies<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    struct Dependencies;
    impl<'de> Visitor<'de> for Dependencies {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a map of unique registry package names and version constraints")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut dependencies = BTreeMap::new();
            while let Some((name, version)) = map.next_entry::<String, String>()? {
                if dependencies.insert(name, version).is_some() {
                    return Err(de::Error::custom("duplicate recipe dependency"));
                }
            }
            Ok(dependencies)
        }
    }
    deserializer.deserialize_map(Dependencies)
}
