//! File system utilities

pub mod volume;

/// Join a root directory and a relative path using the OS-native separator.
///
/// The result keeps the platform's own separators (backslashes on Windows,
/// forward slashes elsewhere) so it can be used directly for filesystem
/// operations and shown to the user as a native path. Callers that need a URL
/// must convert separators themselves (the frontend `fileUrl` helper does this).
/// Both `/` and `\` are accepted as separators on input.
pub fn join_path(root: &str, relative: &str) -> String {
    let rel = relative.trim_start_matches(|c| c == '/' || c == '\\');
    std::path::Path::new(root)
        .join(rel)
        .to_string_lossy()
        .to_string()
}
