//! Where the styles taken from Sotis are kept: a folder next to the database.

use std::path::{Path, PathBuf};

use crate::profile_folder::{files, name_of};
use crate::{StoreError, Style, StyleNote};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleList {
    /// By name.
    pub styles: Vec<Style>,
    /// Files that cannot be read.
    pub damaged: Vec<String>,
}

/// What became of one style of Sotis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakenStyle {
    pub name: String,
    pub notes: Vec<StyleNote>,
    /// Nothing was made of a file that cannot be read.
    pub is_damaged: bool,
}

pub struct StyleFolder(PathBuf);

impl StyleFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub fn list(&self) -> Result<StyleList, StoreError> {
        let mut list = StyleList::default();
        for file in files(&self.0, "json")? {
            match Style::read(&file) {
                Ok(style) => list.styles.push(style),
                Err(_) => list.damaged.push(name_of(&file)),
            }
        }
        Ok(list)
    }

    /// Reads every style of a folder of Sotis. The files of Sotis are not changed.
    pub fn take_from_sotis(&self, program: &Path) -> Result<Vec<TakenStyle>, StoreError> {
        let files = files(&program.join("style"), "prf")?;
        if files.is_empty() {
            return Err(StoreError::NoStyles);
        }
        std::fs::create_dir_all(&self.0)?;
        files.iter().map(|f| self.take(f, program)).collect()
    }

    fn take(&self, file: &Path, program: &Path) -> Result<TakenStyle, StoreError> {
        let name = name_of(file);
        match Style::read_prf(file, program) {
            Ok(found) => {
                found.style.write(&self.0.join(format!("{name}.json")))?;
                Ok(TakenStyle {
                    name,
                    notes: found.notes,
                    is_damaged: false,
                })
            }
            Err(StoreError::BadStyle) => Ok(TakenStyle {
                name,
                notes: Vec::new(),
                is_damaged: true,
            }),
            Err(e) => Err(e),
        }
    }
}
