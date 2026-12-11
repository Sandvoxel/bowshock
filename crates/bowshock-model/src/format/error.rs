use std::fmt;

use super::FormatVersion;

/// Why a document could not be loaded.
#[derive(Debug)]
pub enum FormatError {
    /// The bytes do not start with the Bowshock magic (or are too short to).
    NotBowshock,
    /// The file needs a newer reader than this build: the format it requires, and the app version that wrote it (empty if
    /// unknown).
    NeedsNewer {
        /// The least format version that reads the file.
        requires: FormatVersion,
        /// [`Meta::written_with`].
        written_with: String,
    },
    /// The compressed stream or the CBOR inside it is damaged, or is not the shape of a rocket document.
    Corrupt(String),
    /// Well-formed but inconsistent, with what is wrong.
    Invalid(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::NotBowshock => write!(f, "Not a Bowshock document"),
            FormatError::NeedsNewer { requires, written_with } if !written_with.is_empty() => {
                write!(f, "Made with Bowshock {written_with} (file format {requires}); update Bowshock to open it")
            }
            FormatError::NeedsNewer { requires, .. } => write!(f, "Needs a newer Bowshock (file format {requires})"),
            FormatError::Corrupt(why) => write!(f, "damaged Bowshock document: {why}"),
            FormatError::Invalid(why) => write!(f, "inconsistent rocket document: {why}"),
        }
    }
}

impl std::error::Error for FormatError {}
