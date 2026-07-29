// #########
// # Error #
// #########
//
// The crate-level error. Each module defines its own error enum and a `From`
// impl that lifts it into a variant here, so failures compose upward into the
// single type `main` returns. Variants arrive with the modules that produce
// them.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use crate::app::Error as AppError;
use crate::platform::Error as PlatformError;
use crate::render::Error as RenderError;

#[derive(Debug)]
pub enum Error {
    Platform(PlatformError),
    Render(RenderError),
    App(AppError),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::Platform(platform_error) => {
                write!(formatter, "platform error: {platform_error}")
            }
            Error::Render(render_error) => {
                write!(formatter, "render error: {render_error}")
            }
            Error::App(app_error) => {
                write!(formatter, "app error: {app_error}")
            }
        }
    }
}

impl StandardError for Error {
    fn source(&self) -> Option<&(dyn StandardError + 'static)> {
        match self {
            Error::Platform(platform_error) => Some(platform_error),
            Error::Render(render_error) => Some(render_error),
            Error::App(app_error) => Some(app_error),
        }
    }
}

impl From<PlatformError> for Error {
    fn from(platform_error: PlatformError) -> Self {
        Error::Platform(platform_error)
    }
}

impl From<RenderError> for Error {
    fn from(render_error: RenderError) -> Self {
        Error::Render(render_error)
    }
}

impl From<AppError> for Error {
    fn from(app_error: AppError) -> Self {
        Error::App(app_error)
    }
}
