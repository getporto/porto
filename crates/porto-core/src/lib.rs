use std::path::PathBuf;

pub mod integration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framework {
    /// Stable lowercase identifier used by recipe targeting.
    pub id: &'static str,
    /// Human-readable framework name.
    pub name: &'static str,
    /// Router evidence for frameworks that expose more than one router.
    pub router: Option<&'static str>,
    /// Declared version constraint, not a resolved lockfile version.
    pub version: Option<String>,
    /// Directory or manifest evidence that produced this detection.
    pub evidence: Vec<String>,
    /// Compatibility warning for this framework, separate from manager warnings.
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub ecosystem: &'static str,
    pub managers: Vec<&'static str>,
    pub warning: Option<String>,
    pub frameworks: Vec<Framework>,
}
