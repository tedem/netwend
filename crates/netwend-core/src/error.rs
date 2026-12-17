use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot access {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("config is not valid TOML: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("config cannot be written: {0}")]
    Serialize(#[from] toml::ser::Error),

    #[error("config schema version {found} is not supported (expected {supported})")]
    UnsupportedSchema { found: u32, supported: u32 },

    #[error("invalid config: {0}")]
    InvalidConfig(String),

    #[error("profile `{0}` does not exist")]
    UnknownProfile(String),

    #[error("network adapter failed: {0}")]
    Adapter(String),

    #[error("{0}")]
    Unsupported(String),
}

impl Error {
    /// Process exit code. The CLI and the desktop app report the same codes.
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Io { .. } => 3,
            Error::Parse(_)
            | Error::Serialize(_)
            | Error::UnsupportedSchema { .. }
            | Error::InvalidConfig(_) => 4,
            Error::UnknownProfile(_) => 5,
            Error::Adapter(_) => 6,
            Error::Unsupported(_) => 8,
        }
    }
}
