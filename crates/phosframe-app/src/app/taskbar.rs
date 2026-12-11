//! Windows taskbar integration of the main window (the documented, stable parts on Windows 11):
//! - buttons under the taskbar preview (thumbnail toolbar, up to 7, the user picks them),
//! - jump list tasks (right click on the taskbar button / Start menu entry),
//! - the taskbar button's state: a red / amber dot while recording, a busy indicator while
//!   exporting.
//!
//! The icons are Phosframe's own vector icons, drawn by egui's tessellator and filled in software.

use super::*;
use std::sync::OnceLock;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::{HSTRING, Interface};

/// Thumbnail-toolbar button ids start here (WM_COMMAND low word).
const FIRST_ID: u32 = 4100;
const SUBCLASS_ID: usize = 0x51_70FF;

/// Where the subclassed window procedure sends what it sees.
static SINK: OnceLock<(
    std::sync::mpsc::Sender<crate::shell::ShellEvent>,
    egui::Context,
)> = OnceLock::new();
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns the handle returned by CreateIconIndirect.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

fn update_overlay(applied: &mut u8, wanted: u8, apply: impl FnOnce() -> bool) -> bool {
    if *applied == wanted {
        return true;
    }
    if apply() {
        *applied = wanted;
        true
    } else {
        false
    }
}

#[derive(Default)]
pub(super) struct TaskbarState {
    list: Option<ITaskbarList3>,
    subclassed: bool,
    /// Buttons currently on the thumbnail toolbar (their action ids) and their icons.
    buttons: Vec<String>,
    /// What the buttons were added with: their icons and clicks stay with these actions until
    /// the taskbar button is created again (Windows does not let them be replaced).
    shown: Vec<String>,
    icons: Vec<OwnedIcon>,
    /// The taskbar button exists (TaskbarButtonCreated seen or the first try worked).
    ready: bool,
    /// Overlay dot shown: 0 none, 1 recording, 2 paused.
    overlay: u8,
    dots: [Option<OwnedIcon>; 2],
    pixel_icons: bool,
    busy: bool,
    /// Jump list as last written: None = never / removed.
    jump: Option<Vec<String>>,
}

/// Phosframe icon `icon` as straight-alpha RGBA, `size` pixels square, in `color`.
pub(super) fn icon_rgba(icon: Icon, size: u32, color: Color32) -> Vec<u8> {
    let ctx = egui::Context::default();
    let s = size as f32;
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(s, s))),
            ..Default::default()
        },
        |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            widgets::paint_icon(
                &painter,
                Rect::from_min_size(Pos2::ZERO, vec2(s, s)),
                icon,
                color,
            );
        },
    );
    // the font atlas this throw-away context made is not uploaded anywhere: dropping it
    // unapplied is a debug assertion in epaint (debug builds and tests ended here)
    out.textures_delta.clear();
    let prims = ctx.tessellate(out.shapes, 1.0);
    let mut acc = vec![[0f32; 4]; (size * size) as usize]; // premultiplied
    for p in prims {
        let egui::epaint::Primitive::Mesh(m) = p.primitive else {
            continue;
        };
        for t in m.indices.as_chunks::<3>().0 {
            let v = [
                &m.vertices[t[0] as usize],
                &m.vertices[t[1] as usize],
                &m.vertices[t[2] as usize],
            ];
            fill_triangle(&mut acc, size, v);
        }
    }
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for (i, c) in acc.iter().enumerate() {
        let a = c[3].clamp(0.0, 1.0);
        if a > 0.0 {
            for k in 0..3 {
                rgba[i * 4 + k] = ((c[k] / a).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            rgba[i * 4 + 3] = (a * 255.0).round() as u8;
        }
    }
    rgba
}

/// Software fill of one tessellated triangle (vertex colours, pixel centres), "over" blending.
fn fill_triangle(acc: &mut [[f32; 4]], size: u32, v: [&egui::epaint::Vertex; 3]) {
    let (a, b, c) = (v[0].pos, v[1].pos, v[2].pos);
    let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if area.abs() < 1e-6 {
        return;
    }
    let minx = a.x.min(b.x).min(c.x).floor().max(0.0) as i32;
    let maxx = a.x.max(b.x).max(c.x).ceil().min(size as f32 - 1.0) as i32;
    let miny = a.y.min(b.y).min(c.y).floor().max(0.0) as i32;
    let maxy = a.y.max(b.y).max(c.y).ceil().min(size as f32 - 1.0) as i32;
    let col = |vx: &egui::epaint::Vertex| {
        let c = egui::Rgba::from(vx.color);
        [c.r(), c.g(), c.b(), c.a()] // premultiplied, linear
    };
    let (ca, cb, cc) = (col(v[0]), col(v[1]), col(v[2]));
    for y in miny..=maxy {
        for x in minx..=maxx {
            let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((b.x - p.x) * (c.y - p.y) - (c.x - p.x) * (b.y - p.y)) / area;
            let w1 = ((c.x - p.x) * (a.y - p.y) - (a.x - p.x) * (c.y - p.y)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let src: [f32; 4] = std::array::from_fn(|k| ca[k] * w0 + cb[k] * w1 + cc[k] * w2);
            let d = &mut acc[(y as u32 * size + x as u32) as usize];
            for k in 0..4 {
                d[k] = src[k] + d[k] * (1.0 - src[3]);
            }
        }
    }
}

/// An icon handle from straight-alpha RGBA (32-bit colour bitmap with alpha + empty mask).
pub(super) fn hicon_from_rgba(rgba: &[u8], size: u32) -> Option<HICON> {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};
    // SAFETY: the DIB section is written through the pointer GDI returns for it; both bitmaps
    // are deleted after CreateIconIndirect copied them.
    unsafe {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
        for (d, s) in px
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

/// A round dot (overlay icon: red = recording, amber = paused).
fn dot_icon(r: u8, g: u8, b: u8) -> Option<HICON> {
    let n = 16u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
            let a = (7.5 - d).clamp(0.0, 1.0);
            let i = ((y * n + x) * 4) as usize;
            if d < 6.0 {
                rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
            } else if a > 0.0 {
                rgba[i..i + 4].copy_from_slice(&[10, 14, 11, (a * 255.0) as u8]);
            }
        }
    }
    hicon_from_rgba(&rgba, n)
}

/// Window procedure hook of the main window: thumbnail-toolbar clicks and "taskbar button created".
unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    use crate::shell::ShellEvent;
    const WM_COMMAND: u32 = 0x0111;
    const THBN_CLICKED: usize = 0x1800;
    let event = if Some(&msg) == TASKBAR_CREATED.get() {
        Some(ShellEvent::TaskbarCreated)
    } else if msg == WM_COMMAND && (wp.0 >> 16) & 0xFFFF == THBN_CLICKED {
        let id = (wp.0 & 0xFFFF) as u32;
        id.checked_sub(FIRST_ID).map(ShellEvent::ThumbButton)
    } else {
        None
    };
    if let (Some(e), Some((tx, ctx))) = (event, SINK.get()) {
        let _ = tx.send(e);
        ctx.request_repaint();
    }
    // SAFETY: the message goes on to winit's window procedure unchanged.
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

impl App {
    /// Every frame: keeps the thumbnail toolbar, the jump list and the button state in step with
    /// the settings and with what Phosframe is doing. Cheap when nothing changed.
    pub(super) fn taskbar_tick(&mut self, ctx: &egui::Context) {
        if self.hwnd == 0 || std::env::var_os("PHOSFRAME_SHOT").is_some() {
            return;
        }
        let hwnd = HWND(self.hwnd as *mut _);
        let on = self.features.compact_bar;
        let t = &mut self.taskbar;
        if t.list.is_none() {
            // SAFETY: COM is initialised on the UI thread by winit (OLE for drag and drop).
            t.list = unsafe {
                windows::Win32::System::Com::CoCreateInstance::<_, ITaskbarList3>(
                    &TaskbarList,
                    None,
                    windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
                )
                .ok()
                .filter(|l| l.HrInit().is_ok())
            };
            if t.list.is_none() {
                return;
            }
        }
        if !t.subclassed {
            let _ = SINK.set((self.startup.events_tx.clone(), ctx.clone()));
            // SAFETY: registered once; the subclass lives as long as the window.
            unsafe {
                let m = windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(
                    &HSTRING::from("TaskbarButtonCreated"),
                );
                let _ = TASKBAR_CREATED.set(m);
                t.subclassed =
                    SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0).as_bool();
            }
            t.ready = true; // the button usually exists already: try now, again on the message
        }
        let Some(list) = t.list.clone() else { return };

        // thumbnail toolbar: the buttons can only be added once per taskbar button; later
        // changes hide the ones not wanted (Windows keeps the count fixed)
        let configured: Vec<String> = if on && self.bar_cfg.taskbar_buttons {
            self.bar_cfg
                .thumb_buttons
                .iter()
                .filter(|b| phosframe_config::BAR_BUTTONS.contains(&b.as_str()))
                .take(7)
                .cloned()
                .collect()
        } else {
            vec![]
        };
        let want: Vec<_> = configured
            .iter()
            .filter(|b| bar::available(b, &self.features, self.cap.last_region.is_some()))
            .cloned()
            .collect();
        let adding = t.shown.is_empty();
        let pixels = widgets::pixel_icons();
        if t.ready
            && ((adding && !want.is_empty())
                || (!adding && (want != t.buttons || pixels != t.pixel_icons)))
        {
            let slots = if adding { &configured } else { &t.shown };
            let size = 16 * (ctx.pixels_per_point().max(1.0).round() as u32);
            let color = self.p.accent;
            let mut btns = vec![];
            let mut made = vec![];
            for (i, id) in slots.iter().enumerate() {
                let rgba = icon_rgba(bar::icon_of(id), size, color);
                let Some(h) = hicon_from_rgba(&rgba, size) else {
                    break;
                };
                made.push(OwnedIcon(h));
                let mut tip = [0u16; 260];
                for (k, c) in self
                    .i18n
                    .t(bar::label_of(id))
                    .encode_utf16()
                    .take(259)
                    .enumerate()
                {
                    tip[k] = c;
                }
                btns.push(THUMBBUTTON {
                    dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                    iId: FIRST_ID + i as u32,
                    hIcon: h,
                    szTip: tip,
                    dwFlags: if want.contains(id) {
                        THBF_ENABLED
                    } else {
                        THBF_HIDDEN
                    },
                    ..Default::default()
                });
            }
            // Windows retains its own copies. On failure keep the previous state and handles.
            let accepted = btns.len() == slots.len()
                && unsafe {
                    if adding {
                        list.ThumbBarAddButtons(hwnd, &btns)
                    } else {
                        list.ThumbBarUpdateButtons(hwnd, &btns)
                    }
                }
                .is_ok();
            if accepted {
                t.icons = made;
                if adding {
                    t.shown.clone_from(&configured);
                }
                t.buttons = want;
                t.pixel_icons = pixels;
                test_log(&format!("taskbar buttons {}", t.buttons.len()));
            } else if adding && btns.len() == slots.len() {
                t.ready = false;
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }

        // the button's state: red / amber dot while recording, busy while exporting
        let overlay = if !(on && self.bar_cfg.taskbar_state) {
            0
        } else {
            match (&self.rec, &self.steps.rec) {
                (Some(s), _) if s.rec.as_ref().is_some_and(|r| r.shared.clock.is_paused()) => 2,
                (Some(_), _) => 1,
                (None, Some(_)) => {
                    if self.steps.rec_paused {
                        2
                    } else {
                        1
                    }
                }
                _ => 0,
            }
        };
        let accepted = update_overlay(&mut t.overlay, overlay, || {
            let icon = if overlay == 0 {
                HICON::default()
            } else {
                let index = usize::from(overlay - 1);
                if t.dots[index].is_none() {
                    let rgb = [(230, 50, 50), (240, 170, 40)][index];
                    t.dots[index] = dot_icon(rgb.0, rgb.1, rgb.2).map(OwnedIcon);
                }
                let Some(icon) = &t.dots[index] else {
                    return false;
                };
                icon.0
            };
            let desc = if overlay == 0 {
                String::new()
            } else {
                self.i18n.t("bar-recording")
            };
            // SAFETY: the icon remains owned by the taskbar state during the call.
            let ok = unsafe { list.SetOverlayIcon(hwnd, icon, &HSTRING::from(desc)) }.is_ok();
            if ok {
                test_log(&format!("taskbar overlay {overlay}"));
            }
            ok
        });
        if !accepted {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        // video export: real progress (‰); guide export: busy
        let video_progress = self
            .video
            .video_ed
            .as_ref()
            .and_then(|e| e.export_progress.as_ref())
            .map(|p| p.load(std::sync::atomic::Ordering::Relaxed) as u64);
        let busy =
            on && self.bar_cfg.taskbar_state && (self.steps.exporting || video_progress.is_some());
        if busy != t.busy {
            let flag = if busy && video_progress.is_none() {
                TBPF_INDETERMINATE
            } else if busy {
                TBPF_NORMAL
            } else {
                TBPF_NOPROGRESS
            };
            // SAFETY: plain COM call.
            let _ = unsafe { list.SetProgressState(hwnd, flag) };
            test_log(&format!("taskbar busy {busy}"));
            t.busy = busy;
        }
        if busy && let Some(v) = video_progress {
            // SAFETY: plain COM call.
            let _ = unsafe { list.SetProgressValue(hwnd, v.min(1000), 1000) };
            ctx.request_repaint_after(Duration::from_millis(300));
        }

        // jump list: the actions as tasks (they start Phosframe with --action <id>)
        let jump: Option<Vec<String>> = (on && self.bar_cfg.jump_list).then(|| {
            [
                "region",
                "fullscreen",
                "window",
                "video",
                "steps",
                "color",
                "viewer",
            ]
            .iter()
            .filter(|s| bar::available(s, &self.features, self.cap.last_region.is_some()))
            .map(|s| s.to_string())
            .collect()
        });
        if jump != t.jump {
            let titles: Vec<(String, String)> = jump
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(|id| {
                    let l = self.i18n.t(bar::label_of(&id));
                    (id, l)
                })
                .collect();
            match write_jump_list(&titles) {
                Ok(()) => test_log(&format!("jump list {}", titles.len())),
                Err(e) => tracing::warn!("jump list: {e}"),
            }
            self.taskbar.jump = jump;
        }
    }

    /// A click on a thumbnail-toolbar button.
    pub(super) fn thumb_button(&mut self, ctx: &egui::Context, i: u32) {
        // the action whose icon the button shows (a changed set takes effect after a restart)
        if !self.taskbar.buttons.is_empty()
            && let Some(id) = self
                .taskbar
                .shown
                .get(i as usize)
                .filter(|id| self.taskbar.buttons.contains(id))
                .cloned()
        {
            self.bar_action(ctx, &id);
        }
    }

    /// The taskbar button was (re)created (Explorer restart): add the buttons again.
    pub(super) fn taskbar_created(&mut self) {
        self.taskbar.ready = true;
        self.taskbar.buttons.clear();
        self.taskbar.shown.clear();
        // the old button and its toolbar are gone: so is the use of their icons
        self.taskbar.icons.clear();
        self.taskbar.overlay = 0;
        self.taskbar.busy = false;
    }
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    #[test]
    fn partial_dot_sets_release_every_handle() {
        const CHILD: &str = "PHOSFRAME_TEST_ICON_COUNT_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "app::taskbar::overlay_tests::partial_dot_sets_release_every_handle",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        use windows::Win32::System::Threading::{
            GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources,
        };
        // SAFETY: query this dedicated test process; no other UI tests run here.
        let counts = || unsafe {
            [
                GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS),
                GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS),
            ]
        };
        drop(OwnedIcon(dot_icon(230, 50, 50).unwrap()));
        for index in 0..2 {
            let before = counts();
            let mut state = TaskbarState::default();
            state.dots[index] = Some(OwnedIcon(dot_icon(230, 50, 50).unwrap()));
            drop(state);
            let after = counts();
            println!("partial icon {index}: USER/GDI {before:?} -> {after:?}");
            assert_eq!(before, after);
        }
    }

    #[test]
    fn rejected_change_and_removal_are_retried() {
        let mut applied = 0;
        for wanted in [1, 2, 0] {
            let previous = applied;
            assert!(!update_overlay(&mut applied, wanted, || false));
            assert_eq!(applied, previous);
            assert!(update_overlay(&mut applied, wanted, || true));
            assert_eq!(applied, wanted);
            assert!(update_overlay(&mut applied, wanted, || panic!(
                "duplicate update"
            )));
        }
    }
}

/// Writes the jump list tasks (empty: removes the list).
fn write_jump_list(tasks: &[(String, String)]) -> Result<(), String> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemAlloc};
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    let e = |x: windows::core::Error| x.to_string();
    let exe = std::env::current_exe().map_err(|x| x.to_string())?;
    // SAFETY: COM objects are reference counted; strings live for each call; the PROPVARIANT's
    // string is allocated with CoTaskMemAlloc and freed by PropVariantClear.
    unsafe {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        if tasks.is_empty() {
            return list.DeleteList(None).map_err(e);
        }
        let mut slots = 0u32;
        let _removed: IObjectArray = list.BeginList(&mut slots).map_err(e)?;
        let coll: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        for (id, title) in tasks {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(e)?;
            link.SetPath(&HSTRING::from(exe.as_os_str())).map_err(e)?;
            link.SetArguments(&HSTRING::from(format!("--action {id}")))
                .map_err(e)?;
            link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)
                .map_err(e)?;
            link.SetDescription(&HSTRING::from(title.as_str()))
                .map_err(e)?;
            let store: IPropertyStore = link.cast().map_err(e)?;
            let wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
            let mem = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
            if mem.is_null() {
                return Err("out of memory".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), mem, wide.len());
            let mut pv = PROPVARIANT::default();
            (*pv.Anonymous.Anonymous).vt = VT_LPWSTR;
            (*pv.Anonymous.Anonymous).Anonymous.pwszVal = windows::core::PWSTR(mem);
            let r = store
                .SetValue(&PKEY_Title, &pv)
                .and_then(|_| store.Commit());
            let _ = PropVariantClear(&mut pv);
            r.map_err(e)?;
            coll.AddObject(&link).map_err(e)?;
        }
        let arr: IObjectArray = coll.cast().map_err(e)?;
        list.AddUserTasks(&arr).map_err(e)?;
        list.CommitList().map_err(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_icon_is_drawn() {
        for id in phosframe_config::BAR_BUTTONS {
            let px = icon_rgba(super::super::bar::icon_of(id), 20, Color32::WHITE);
            assert_eq!(px.len(), 20 * 20 * 4);
            let lit = px.chunks(4).filter(|p| p[3] > 128).count();
            // something visible, but not a filled square
            assert!(lit > 8 && lit < 20 * 20 - 8, "{id}: {lit}");
        }
    }
}
