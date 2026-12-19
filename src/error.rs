//! Error type.

use std::fmt;

/// Errors produced when rendering or saving a chart.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Writing the output file failed.
    Io(std::io::Error),
    /// The file extension isn't a supported output format.
    UnsupportedFormat(String),
    /// Rasterizing the SVG failed.
    Render(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "i/o error: {e}"),
            Error::UnsupportedFormat(ext) => {
                write!(f, "unsupported output format: {ext:?} (use .svg or .png)")
            }
            Error::Render(m) => write!(f, "render error: {m}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
