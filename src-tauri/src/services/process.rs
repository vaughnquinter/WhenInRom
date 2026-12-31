use crate::error::AppResult;
use crate::services::platform;
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn no_window_command(program: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new(program)
    }
}

pub fn reveal_in_explorer(raw_path: &str) -> AppResult<()> {
    platform::reveal_in_file_manager(raw_path)
}

pub fn open_folder_in_explorer(dir: &Path) -> AppResult<()> {
    platform::open_folder(dir)
}
