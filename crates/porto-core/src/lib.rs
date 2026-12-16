use std::path::PathBuf;

pub mod integration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub ecosystem: &'static str,
    pub managers: Vec<&'static str>,
    pub warning: Option<String>,
}
