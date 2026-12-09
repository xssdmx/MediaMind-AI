//! Child-process helpers.
//!
//! On Windows, spawning a console program (ffmpeg/ffprobe) from a GUI app
//! pops up a console window. Every external process goes through
//! [`command`] so those flashes never appear.

use std::process::Command;

/// Create a `Command` that does not open a console window on Windows.
pub fn command(program: &str) -> Command {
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
