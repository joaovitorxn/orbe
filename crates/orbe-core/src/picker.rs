//! A janela "Abrir" do Windows. Bloqueia: chamar fora da thread da interface.

use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS,
    FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::PCWSTR;

use crate::win::wide;

/// Mostra so os ficheiros de `patterns` ("*.exe;*.lnk"). `None`: desistiu.
/// Um atalho escolhido vem como atalho, para se lhe lerem os parametros.
pub fn pick_file(owner: isize, title: &str, label: &str, patterns: &str) -> Option<PathBuf> {
    let (title, label, patterns) = (wide(title), wide(label), wide(patterns));
    // SAFETY: esta thread e so desta janela; os textos vivem ate ao fim dela.
    unsafe {
        let started =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let show = || -> windows::core::Result<PathBuf> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_FILEMUSTEXIST
                    | FOS_NODEREFERENCELINKS
                    | FOS_DONTADDTORECENT,
            )?;
            dialog.SetTitle(PCWSTR(title.as_ptr()))?;
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(label.as_ptr()),
                pszSpec: PCWSTR(patterns.as_ptr()),
            }])?;
            dialog.Show(Some(HWND(owner as *mut _)))?;
            let chosen = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = chosen.to_string().map(PathBuf::from);
            CoTaskMemFree(Some(chosen.0 as *const _));
            path.map_err(|_| windows::core::Error::empty())
        };
        let result = show().ok();
        if started {
            CoUninitialize();
        }
        result
    }
}
