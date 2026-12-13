//! Mở thư mục / hiện file trong Explorer.
//!
//! Không dùng `ShellExecute` (plugin opener) cho thư mục: trên một số máy lời gọi đó chờ Explorer mãi
//! không trả về (nút "Mở thư mục" của trang Addon bị treo, chạy trên luồng chính thì treo cả app).
//! Chạy thẳng `explorer.exe` thì không phải chờ gì.

use std::path::Path;
use std::process::Command;

/// Mở thư mục trong Explorer.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Err(format!("Folder not found: {}", dir.display()));
    }
    explorer(&[dir.as_os_str()])
}

/// Mở Explorer ở thư mục chứa `file`, chọn sẵn file đó.
pub fn reveal(file: &Path) -> Result<(), String> {
    let mut arg = std::ffi::OsString::from("/select,");
    arg.push(file.as_os_str());
    explorer(&[arg.as_os_str()])
}

fn explorer(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    #[cfg(windows)]
    {
        let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        // Explorer trả mã thoát 1 cả khi mở thành công, nên không chờ, không xét mã thoát.
        Command::new(Path::new(&windir).join("explorer.exe"))
            .args(args)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open Explorer: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = (args, Command::new("true"));
        Err("Only supported on Windows".into())
    }
}
