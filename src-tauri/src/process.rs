//! Child-process helpers.
//!
//! On Windows, spawning a console program (ffmpeg/ffprobe) from a GUI app
//! pops up a console window. Every external process goes through
//! [`command`] so those flashes never appear.

use std::process::Command;

/// Create a `Command` that does not open a console window on Windows.
///
/// `ffmpeg` / `ffprobe` resolve to the copy managed by [`crate::ffmpeg`] when
/// the user installed one from Settings; otherwise the bare name is used and
/// the OS looks it up on `PATH`.
pub fn command(program: &str) -> Command {
    let program = match program {
        "ffmpeg" | "ffprobe" => crate::ffmpeg::resolve(program),
        _ => program.to_string(),
    };

    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}
