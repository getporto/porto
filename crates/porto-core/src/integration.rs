use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq)]
pub enum RecipeSource {
    Bundled,
    Local(PathBuf),
    Remote,
}

#[derive(PartialEq, Eq)]
pub struct IntegrationPlan {
    pub root: PathBuf,
    pub recipe: String,
    pub recipe_version: String,
    pub recipe_package: String,
    pub recipe_source: RecipeSource,
    pub recipe_input: String,
    pub presentation: Option<RecipePresentation>,
    pub framework: &'static str,
    pub framework_requirement: String,
    pub manager: &'static str,
    pub manifest_before: String,
    pub input_fingerprints: Vec<(&'static str, Option<u64>)>,
    pub operations: Vec<Operation>,
    pub verification: Vec<Verification>,
    pub notes: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RecipePresentation {
    pub title: String,
    pub color: Option<RecipeColor>,
    pub art: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RecipeColor {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Operation {
    NativeInstall {
        executable: &'static str,
        args: Vec<String>,
    },
    Artisan(ArtisanStep),
    CreateFile {
        path: &'static str,
        content: String,
    },
    ReplacePrefix {
        path: &'static str,
        original: String,
        before: String,
        after: String,
    },
    AppendFile {
        path: &'static str,
        original: String,
        appended: String,
    },
    PrismaGenerate {
        executable: &'static str,
        args: Vec<String>,
    },
    DashildInit {
        executable: &'static str,
        args: Vec<String>,
        better_auth: bool,
        creates: Vec<String>,
        updates: Vec<String>,
    },
    PrismaMigrateDeploy {
        executable: &'static str,
        args: Vec<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArtisanStep {
    InstallPanel,
    Migrate,
    CreateUser,
}

impl ArtisanStep {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::InstallPanel => &[
                "artisan",
                "filament:install",
                "--panels",
                "--no-interaction",
            ],
            Self::Migrate => &["artisan", "migrate", "--no-interaction"],
            Self::CreateUser => &["artisan", "make:filament-user", "--panel=admin"],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::InstallPanel => "install the Filament admin panel and publish its assets",
            Self::Migrate => "run all pending Laravel migrations against the configured database",
            Self::CreateUser => "create a user for the Filament admin panel",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verification {
    DependencyDeclared { package: String, constraint: String },
    FileContains { path: &'static str, text: String },
    FilamentLoginRoute,
    PrismaMetadata { path: &'static str },
    DashildDoctor,
}
