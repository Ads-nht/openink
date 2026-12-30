//! Windows' own file dialogs.

use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::core::w;

/// Lets the user pick PDFs. Empty when they cancel.
pub fn pick_pdfs(window: isize) -> Vec<PathBuf> {
    let pick = || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PDF"), pszSpec: w!("*.pdf") }])?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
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
