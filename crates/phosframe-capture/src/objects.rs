//! Object capture: bounding boxes of UI elements (buttons, panels, lists…) via UI Automation.
//! Enumeration can take a while in large apps, so callers run it on a background thread.

use crate::PxRect;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_BoundingRectanglePropertyId,
};

/// Element rectangles inside a top-level window (physical pixels), at most `limit` of them.
pub fn ui_elements(hwnd: isize, limit: usize) -> Vec<PxRect> {
    // SAFETY: COM is initialised for this (worker) thread and released before returning;
    // all interfaces are dropped before CoUninitialize.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let out = (|| -> windows::core::Result<Vec<PxRect>> {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = uia.ElementFromHandle(HWND(hwnd as *mut core::ffi::c_void))?;
            let cond = uia.CreateTrueCondition()?;
            let cache = uia.CreateCacheRequest()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
            let all = root.FindAllBuildCache(TreeScope_Descendants, &cond, &cache)?;
            let n = all.Length()?.max(0) as usize;
            let mut v = Vec::with_capacity(n.min(limit));
            for i in 0..n.min(limit) {
                let e = all.GetElement(i as i32)?;
                let r = e.CachedBoundingRectangle()?;
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if w >= 6 && h >= 6 {
                    v.push(PxRect {
                        x: r.left,
                        y: r.top,
                        w,
                        h,
                    });
                }
            }
            Ok(v)
        })()
        .unwrap_or_default();
        if init {
            CoUninitialize();
        }
        out
    }
}

/// Smallest element containing the point (the most specific object under the pointer).
pub fn smallest_at(elements: &[PxRect], x: i32, y: i32) -> Option<PxRect> {
    elements
        .iter()
        .filter(|r| r.contains(x, y))
        .min_by_key(|r| r.w as i64 * r.h as i64)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_smallest_containing_rect() {
        let els = [
            PxRect {
                x: 0,
                y: 0,
                w: 500,
                h: 500,
            },
            PxRect {
                x: 10,
                y: 10,
                w: 100,
                h: 40,
            },
            PxRect {
                x: 20,
                y: 15,
                w: 30,
                h: 20,
            },
        ];
        assert_eq!(smallest_at(&els, 25, 20), Some(els[2]));
        assert_eq!(smallest_at(&els, 90, 45), Some(els[1]));
        assert_eq!(smallest_at(&els, 400, 400), Some(els[0]));
        assert_eq!(smallest_at(&els, 900, 900), None);
    }
}
