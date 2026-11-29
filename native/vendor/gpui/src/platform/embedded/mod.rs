//! Embedded platform: run gpui inside a host application's frame loop (e.g. a game) and draw into the host's
//! OpenGL context. There are no OS windows and no run loop: the host pumps tasks, forwards input and asks for
//! frames. Added to this vendored gpui 0.2.2 by panel-lib-gpui; everything else in the crate is unchanged.

mod dispatcher;
mod gl_atlas;
mod gl_renderer;
mod platform;
mod window;

pub use platform::{EmbeddedApp, EmbeddedHost};
