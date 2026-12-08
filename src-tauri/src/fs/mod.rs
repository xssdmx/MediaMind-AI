//! File system utilities

pub mod volume;

/// Join a root directory and a relative path into a normalized path string.
///
/// Always emits forward-slash (`/`) separators so the result can be embedded
/// directly in `file://` URLs on every platform. On Windows, native paths use
/// backslashes, and concatenating a backslash root with a forward slash (or
/// vice-versa) produced invalid URLs that the webview could not load, breaking
/// image previews. Both `/` and `\` are accepted on input.
pub fn join_path(root: &str, relative: &str) -> String {
    let root = root.trim_end_matches(|c| c == '/' || c == '\\');
    let rel = relative.trim_start_matches(|c| c == '/' || c == '\\');

    let joined = if root.is_empty() {
        rel.to_string()
    } else if rel.is_empty() {
        root.to_string()
    } else {
        format!("{}/{}", root, rel)
    };

    joined.replace('\\', "/")
}
