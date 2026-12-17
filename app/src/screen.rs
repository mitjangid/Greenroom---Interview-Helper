//! Screen text capture adapters. Windows uses UI Automation (UIA).
//! macOS Accessibility and Linux AT-SPI2 / OCR / Wayland portal are not
//! included in this build and return a clear message.

use greenroom_core::screen::ScreenCapture;

/// Capture readable text from the active window. One-shot: called only when
/// the user asks for a capture. The app's own window and password fields are
/// skipped.
pub fn capture_foreground(own_pid: u32, own_hwnd: usize) -> Result<ScreenCapture, String> {
    #[cfg(windows)]
    {
        windows_uia::capture(own_pid, own_hwnd)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (own_pid, own_hwnd);
        Err(
            "Screen reading with the macOS Accessibility API is not included in this build. You can paste the text into the prompt box instead."
                .to_string(),
        )
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = (own_pid, own_hwnd);
        Err(
            "Screen reading with AT-SPI2 is not included in this build. On Wayland, screen capture needs the desktop portal with user consent. You can paste the text into the prompt box instead."
                .to_string(),
        )
    }
}

#[cfg(windows)]
mod windows_uia {
    use greenroom_core::screen::{
        clean_screen_text, is_own_window, should_skip_element, ScreenCapture,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
        IUIAutomationValuePattern, TreeScope_Descendants, UIA_TextPatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    const MAX_ELEMENTS: i32 = 4000;

    fn element_text(element: &IUIAutomationElement) -> Option<String> {
        // Text pattern covers documents, editors, and most text controls.
        if let Ok(pattern) =
            unsafe { element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }
        {
            if let Ok(range) = unsafe { pattern.DocumentRange() } {
                if let Ok(text) = unsafe { range.GetText(-1) } {
                    let text = String::from_utf16_lossy(&text);
                    if !text.trim().is_empty() {
                        return Some(text);
                    }
                }
            }
        }
        // Value pattern covers single-line and multi-line edit fields.
        if let Ok(pattern) =
            unsafe { element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
        {
            if let Ok(value) = unsafe { pattern.CurrentValue() } {
                let value = String::from_utf16_lossy(&value);
                if !value.trim().is_empty() {
                    return Some(value);
                }
            }
        }
        // Fall back to the accessible name for labels and buttons.
        if let Ok(name) = unsafe { element.CurrentName() } {
            let name = String::from_utf16_lossy(&name);
            if !name.trim().is_empty() {
                return Some(name);
            }
        }
        None
    }

    pub fn capture(own_pid: u32, own_hwnd: usize) -> Result<ScreenCapture, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return Err(
                    "No active window was found. Open a window with text and try again."
                        .to_string(),
                );
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
            if is_own_window(own_pid, pid, own_hwnd, hwnd.0 as usize) {
                return Err(
                    "GreenRoom never captures its own window. Open the page or document you want to read, then try again."
                        .to_string(),
                );
            }
            let mut title_buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut title_buf).max(0) as usize;
            let title = String::from_utf16_lossy(&title_buf[..len.min(title_buf.len())]);

            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("Screen reading (UI Automation) is not available: {e}"))?;
            let root = automation.ElementFromHandle(hwnd).map_err(|e| {
                format!(
                    "GreenRoom could not read the active window. Try another window. Details: {e}"
                )
            })?;

            let mut parts: Vec<String> = Vec::new();
            if let Some(text) = element_text(&root) {
                parts.push(text);
            }
            let condition = automation
                .CreateTrueCondition()
                .map_err(|e| format!("Screen reading failed: {e}"))?;
            let elements = root
                .FindAll(TreeScope_Descendants, &condition)
                .map_err(|e| format!("Screen reading failed: {e}"))?;
            let count = elements.Length().unwrap_or(0).min(MAX_ELEMENTS);
            for i in 0..count {
                let Ok(element) = elements.GetElement(i) else {
                    continue;
                };
                let is_password = element
                    .CurrentIsPassword()
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                if should_skip_element(is_password, false) {
                    continue;
                }
                if let Some(text) = element_text(&element) {
                    parts.push(text);
                }
            }
            let text = clean_screen_text(&parts.join("\n"));
            if text.is_empty() {
                return Err(
                    "No readable text was found in the active window. Try a window with text. OCR fallback is not included in this build."
                        .to_string(),
                );
            }
            Ok(ScreenCapture {
                source_title: title,
                text,
                from_ocr: false,
            })
        }
    }
}
