//! panel-lib-gpui native host: a gpui overlay embedded in Minecraft's GL context, driven over JNI.
pub mod assets;
pub mod demo;
pub mod gl_loader;
#[cfg(target_os = "macos")]
pub mod headless;
pub mod host;
pub mod jni_api;
pub mod logger;
pub mod overlay;
pub mod protocol;
