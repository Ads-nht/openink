//! Windows' own file dialogs.

use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{PCWSTR, w};

/// Lets the user pick PDFs. Empty when they cancel.
pub fn pick_pdfs(window: isize) -> Vec<PathBuf> {
    pick(window, w!("PDF"), w!("*.pdf"), true)
}

/// Lets the user pick one PNG or JPG; the window in front owns the dialog. None when they cancel.
pub fn pick_picture() -> Option<PathBuf> {
    let window = unsafe { GetForegroundWindow() }.0 as isize;
    pick(window, w!("Pictures"), w!("*.png;*.jpg;*.jpeg"), false).pop()
}

fn pick(window: isize, name: PCWSTR, spec: PCWSTR, several: bool) -> Vec<PathBuf> {
    let pick = || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: name, pszSpec: spec }])?;
        let many = if several { FOS_ALLOWMULTISELECT } else { Default::default() };
        dialog.SetOptions(dialog.GetOptions()? | many | FOS_FORCEFILESYSTEM)?;
        dialog.Show(Some(HWND(window as *mut _)))?;
        let items = dialog.GetResults()?;
        let mut paths = vec![];
        for i in 0..items.GetCount()? {
            let name = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            paths.push(PathBuf::from(String::from_utf16_lossy(name.as_wide())));
            CoTaskMemFree(Some(name.0 as *const _));
        }
        windows::core::Result::Ok(paths)
    };
    pick().unwrap_or_default()
}
