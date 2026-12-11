//! The Windows share sheet (Teams, Mail, Nearby sharing, other apps that accept files).

use std::cell::RefCell;
use std::path::PathBuf;
use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows::core::{HSTRING, Interface, factory};
use windows_collections::IIterable;

thread_local! {
    /// The handler registered for the last share request (manager, token), removed before the next one.
    static LAST: RefCell<Option<(DataTransferManager, i64)>> = const { RefCell::new(None) };
}

fn storage_items(files: &[PathBuf]) -> windows::core::Result<Vec<Option<IStorageItem>>> {
    files
        .iter()
        .map(|p| {
            StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?
                .join()?
                .cast::<IStorageItem>()
                .map(Some)
        })
        .collect()
}

/// Opens the share sheet of `hwnd` offering `files`. Must run on the window's UI thread.
pub fn share_files(hwnd: isize, files: &[PathBuf], title: &str) -> Result<(), String> {
    let e = |e: windows::core::Error| e.to_string();
    let files: Vec<PathBuf> = files
        .iter()
        .map(std::path::absolute)
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    storage_items(&files).map_err(e)?; // fail early (missing file) instead of an empty share sheet
    show(hwnd, title, move || storage_items(&files))
}

/// The OS asks for the bytes when the receiving application opens the shared image.
pub fn share_snapshot(hwnd: isize, path: &std::path::Path, title: &str) -> Result<(), String> {
    use windows::Storage::{
        StreamedFileDataRequestedHandler, StreamedFileFailureMode, Streams::DataWriter,
    };
    let name = HSTRING::from(path.file_name().ok_or("missing filename")?);
    let bytes = std::sync::Arc::new(std::fs::read(path).map_err(|e| e.to_string())?);
    show(hwnd, title, move || {
        let bytes = bytes.clone();
        let handler = StreamedFileDataRequestedHandler::new(move |request| {
            let req = request.ok()?;
            let result = (|| {
                let writer = DataWriter::new()?;
                writer.WriteBytes(&bytes)?;
                let written = req.WriteAsync(&writer.DetachBuffer()?)?.join()?;
                if written as usize != bytes.len() {
                    return Err(windows::core::Error::from_hresult(
                        windows::Win32::Foundation::E_FAIL,
                    ));
                }
                req.Close()
            })();
            if result.is_err() {
                let _ = req.FailAndClose(StreamedFileFailureMode::Failed);
            }
            result
        });
        let file = StorageFile::CreateStreamedFileAsync(&name, &handler, None)?.join()?;
        Ok(vec![Some(file.cast()?)])
    })
}

fn show(
    hwnd: isize,
    title: &str,
    items: impl Fn() -> windows::core::Result<Vec<Option<IStorageItem>>> + Send + 'static,
) -> Result<(), String> {
    let e = |e: windows::core::Error| e.to_string();
    let title = HSTRING::from(title);
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let interop = factory::<DataTransferManager, IDataTransferManagerInterop>().map_err(e)?;
    // SAFETY: the window belongs to this process and thread.
    let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd) }.map_err(e)?;
    LAST.with_borrow_mut(|last| {
        if let Some((m, t)) = last.take() {
            let _ = m.RemoveDataRequested(t);
        }
    });
    let token = manager
        .DataRequested(&TypedEventHandler::<
            DataTransferManager,
            DataRequestedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let data = args.Request()?.Data()?;
                data.Properties()?.SetTitle(&title)?;
                data.SetStorageItemsReadOnly(&IIterable::<IStorageItem>::from(items()?))?;
            }
            Ok(())
        }))
        .map_err(e)?;
    // SAFETY: as above.
    if let Err(err) = unsafe { interop.ShowShareUIForWindow(hwnd) } {
        let _ = manager.RemoveDataRequested(token);
        return Err(e(err));
    }
    LAST.with_borrow_mut(|last| *last = Some((manager, token)));
    Ok(())
}
