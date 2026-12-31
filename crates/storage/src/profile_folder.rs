//! Where the profiles are kept: a folder next to the database. Those taken from Sotis and those of
//! the user lie apart, so taking them again never touches the user's own.

use std::path::{Path, PathBuf};

use crate::{Profile, ProfileNote, StoreError};

const SOTIS: &str = "Sotis";
const OWN: &str = "Свои";
/// Sotis comes with 54 of them.
const MAX_FILES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileOrigin {
    Own,
    Sotis,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SavedProfile {
    pub origin: ProfileOrigin,
    pub profile: Profile,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileList {
    /// By name within an origin, the user's own first.
    pub profiles: Vec<SavedProfile>,
    /// Files that cannot be read.
    pub damaged: Vec<String>,
}

/// What became of one file of Sotis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakenProfile {
    pub name: String,
    pub notes: Vec<ProfileNote>,
    /// Nothing was made of a file that cannot be read.
    pub is_damaged: bool,
    /// Not one of its panels works yet.
    pub is_empty: bool,
}

pub struct ProfileFolder(PathBuf);

impl ProfileFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    fn file(&self, origin: ProfileOrigin, name: &str) -> PathBuf {
        let folder = match origin {
            ProfileOrigin::Own => OWN,
            ProfileOrigin::Sotis => SOTIS,
        };
        // Separators would lead out of the folder.
        let name = name.replace(['/', '\\', ':'], "-");
        self.0.join(folder).join(format!("{name}.json"))
    }

    pub fn list(&self) -> Result<ProfileList, StoreError> {
        let mut list = ProfileList::default();
        for (origin, folder) in [(ProfileOrigin::Own, OWN), (ProfileOrigin::Sotis, SOTIS)] {
            for file in files(&self.0.join(folder), "json")? {
                match Profile::read(&file) {
                    Ok(profile) => list.profiles.push(SavedProfile { origin, profile }),
                    Err(_) => list.damaged.push(name_of(&file)),
                }
            }
        }
        Ok(list)
    }

    /// Reads every profile of a folder of Sotis. The files of Sotis are not changed.
    pub fn take_from_sotis(&self, from: &Path) -> Result<Vec<TakenProfile>, StoreError> {
        // Either the folder of the program or the one with the profiles.
        let inside = from.join("scr");
        let from = if inside.is_dir() { &inside } else { from };
        let files = files(from, "scr")?;
        if files.is_empty() {
            return Err(StoreError::NoProfiles);
        }
        files
            .iter()
            .map(|file| {
                let name = name_of(file);
                match Profile::read_scr(file) {
                    Ok(found) => {
                        self.write(ProfileOrigin::Sotis, &found.profile)?;
                        Ok(TakenProfile {
                            name,
                            notes: found.notes,
                            is_damaged: false,
                            is_empty: !found.profile.has_content(),
                        })
                    }
                    Err(StoreError::BadProfile) => Ok(TakenProfile {
                        name,
                        notes: Vec::new(),
                        is_damaged: true,
                        is_empty: true,
                    }),
                    Err(e) => Err(e),
                }
            })
            .collect()
    }

    fn write(&self, origin: ProfileOrigin, profile: &Profile) -> Result<(), StoreError> {
        let file = self.file(origin, &profile.name);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        profile.write(&file)
    }

    pub fn save_own(&self, profile: &Profile) -> Result<(), StoreError> {
        if profile.name.trim().is_empty() {
            return Err(StoreError::BadProfile);
        }
        self.write(ProfileOrigin::Own, profile)
    }

    pub fn delete_own(&self, name: &str) -> Result<(), StoreError> {
        Ok(std::fs::remove_file(self.file(ProfileOrigin::Own, name))?)
    }
}

pub(crate) fn name_of(file: &Path) -> String {
    file.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Nothing when there is no folder yet.
pub(crate) fn files(folder: &Path, extension: &str) -> Result<Vec<PathBuf>, StoreError> {
    let entries = match std::fs::read_dir(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut files = entries
        .take(MAX_FILES)
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.retain(|f| {
        f.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    });
    files.sort_by_key(|f| name_of(f).to_lowercase());
    Ok(files)
}
