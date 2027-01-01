//! Windows' own file dialogs.

use std::path::PathBuf;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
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
    pick(window, w!("PDF, JPG, PNG, Openink"), w!("*.pdf;*.jpg;*.jpeg;*.png;*.zip;*.openink"), true)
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

/// The user's Documents folder, wherever they keep it.
pub fn documents() -> Option<PathBuf> {
    unsafe {
        let name = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let path = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
        CoTaskMemFree(Some(name.0 as *const _));
        Some(path)
    }
}

/// Copies a file as Explorer does, so it can be pasted in WhatsApp, a mail or a folder.
pub fn copy_file(path: &std::path::Path) -> windows::core::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    const CF_HDROP: u32 = 15;
    // DROPFILES: where the names start, a point, a flag, and "the names are UTF-16".
    let mut bytes: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    bytes.extend(path.as_os_str().encode_wide().chain([0, 0]).flat_map(|c| c.to_le_bytes()));
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let to = GlobalLock(memory) as *mut u8;
        if to.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len());
        let _ = GlobalUnlock(memory);
        // Another program may be looking at the clipboard this very moment.
        let mut tries = 0;
        while let Err(e) = OpenClipboard(None) {
            tries += 1;
            if tries > 20 {
                return Err(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        // From here on the memory belongs to Windows.
        let put = EmptyClipboard().and_then(|_| SetClipboardData(CF_HDROP, Some(HANDLE(memory.0))).map(|_| ()));
        let _ = CloseClipboard();
        put
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn documents_is_a_folder() {
        assert!(super::documents().is_some_and(|d| d.is_dir()));
    }
}
