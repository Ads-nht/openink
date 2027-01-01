//! Windows' own file dialogs.

use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog,
    IShellItem, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, w};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// Lets the user pick PDFs. Empty when they cancel.
pub fn pick_pdfs(window: isize) -> Vec<PathBuf> {
    pick(window, w!("PDF, JPG, PNG"), w!("*.pdf;*.jpg;*.jpeg;*.png"), true)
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
            paths.push(path_of(&items.GetItemAt(i)?)?);
        }
        windows::core::Result::Ok(paths)
    };
    pick().unwrap_or_default()
}

unsafe fn path_of(item: &IShellItem) -> windows::core::Result<PathBuf> {
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
        CoTaskMemFree(Some(name.0 as *const _));
        Ok(path)
    }
}

/// Asks where to save a file of the type `ext` ("pdf" or "png"). Windows asks before an existing
/// file is replaced. None when the user cancels.
pub fn save_file(window: isize, name: &str, ext: &str) -> Option<PathBuf> {
    let pick = || unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        let (label, spec) = if ext == "pdf" { (w!("PDF"), w!("*.pdf")) } else { (w!("PNG picture"), w!("*.png")) };
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: label, pszSpec: spec }])?;
        dialog.SetDefaultExtension(&HSTRING::from(ext))?;
        dialog.SetFileName(&HSTRING::from(name))?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM)?;
        dialog.Show(Some(HWND(window as *mut _)))?;
        path_of(&dialog.GetResult()?)
    };
    pick().ok()
}

/// Lets the user pick a folder. None when they cancel.
pub fn pick_folder(window: isize) -> Option<PathBuf> {
    let pick = || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        dialog.Show(Some(HWND(window as *mut _)))?;
        path_of(&dialog.GetResult()?)
    };
    pick().ok()
}
