//! Nhập bằng giọng nói: dùng Voice typing có sẵn của Windows 11 (Win+H), không cài thêm gì.
//!
//! Giao diện focus ô chat rồi gọi `voice_typing`; Windows mở bảng Voice typing và gõ chữ nhận dạng
//! được thẳng vào ô đang focus. Ngôn ngữ theo ngôn ngữ nhập đang chọn của Windows (có tiếng Việt),
//! cần mạng. API nhận dạng gọi trực tiếp (WinRT / SAPI) không có tiếng Việt nên không dùng.

/// Bấm Win+H (mở / tắt Voice typing).
#[tauri::command]
pub fn voice_typing() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
            SendInput, VK_H, VK_LWIN,
        };
        let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let inputs = [
            key(VK_LWIN, 0),
            key(VK_H, 0),
            key(VK_H, KEYEVENTF_KEYUP),
            key(VK_LWIN, KEYEVENTF_KEYUP),
        ];
        // SAFETY: mảng INPUT hợp lệ, cỡ phần tử đúng với khai báo.
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != inputs.len() {
            return Err("Could not start Windows voice typing".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Voice typing needs Windows 11".into())
}
