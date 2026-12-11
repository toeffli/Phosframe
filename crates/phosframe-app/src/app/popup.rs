//! Menus in a small always-on-top window of their own. The compact bar and the pinned pictures
//! are windows only as large as their content: an egui popup inside them would be cut off at
//! their edge, so their menus open next to them in a window that fits the menu.

use super::*;
use egui::Vec2;
use std::ops::RangeInclusive;

/// Height of a menu row, the heading, a separator and a slider row (points).
const ROW: f32 = 28.0;
const HEADING: f32 = 24.0;
const SEP: f32 = 9.0;
const SLIDER: f32 = 50.0;
const PAD: f32 = 12.0;

/// An open menu window.
pub(super) struct PopupState {
    /// What it opens next to, in screen points (a button, or the pointer as a zero-size rect).
    pub anchor: Rect,
    /// The window had the focus once: losing it again closes the menu.
    focused: bool,
    /// The window was kept out of captures.
    excluded: bool,
    row_focused: bool,
    opened: Instant,
}

impl PopupState {
    pub fn new(anchor: Rect) -> Self {
        Self {
            anchor,
            focused: false,
            excluded: false,
            row_focused: false,
            opened: Instant::now(),
        }
    }
}

fn lost_activation(had_focus: bool, focused: Option<bool>, outside_press: bool) -> bool {
    outside_press || (had_focus && focused == Some(false))
}

fn outside_press(window: &str) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetCursorPos, WindowFromPoint,
    };
    // SAFETY: query only button state and the window under the cursor.
    unsafe {
        if GetAsyncKeyState(VK_LBUTTON.0.into()) >= 0 && GetAsyncKeyState(VK_RBUTTON.0.into()) >= 0
        {
            return false;
        }
        let mut point = POINT::default();
        GetCursorPos(&mut point).is_ok()
            && video_page::own_window(window)
                .is_some_and(|own| GetAncestor(WindowFromPoint(point), GA_ROOT) != own)
    }
}

/// One line of a menu.
pub(super) enum MenuItem<'a, T> {
    /// Picks it and closes the menu; `selected` marks the current choice.
    Button {
        action: T,
        text: &'a str,
        selected: bool,
    },
    /// Switches the value, the menu stays open.
    Toggle {
        text: &'a str,
        on: &'a mut bool,
    },
    /// A labelled slider, the menu stays open.
    Slider {
        text: &'a str,
        value: &'a mut f32,
        range: RangeInclusive<f32>,
    },
    Separator,
}

/// What happened in the menu this frame.
pub(super) struct MenuOut<T> {
    /// Index of the clicked `Button` item.
    pub picked: Option<T>,
    /// Closed without a pick (Escape, or a click anywhere else).
    pub close: bool,
}

/// Nearest Windows work area, in the same points as the owning viewport.
pub(super) fn work_area(point: Pos2, ppp: f32) -> Option<Rect> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    let at = POINT {
        x: (point.x * ppp).round() as i32,
        y: (point.y * ppp).round() as i32,
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: monitor query writes to a sized local structure.
    unsafe { GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info) }
        .as_bool()
        .then(|| {
            let r = info.rcWork;
            Rect::from_min_max(
                pos2(r.left as f32, r.top as f32) / ppp,
                pos2(r.right as f32, r.bottom as f32) / ppp,
            )
        })
}

/// winit initially positions a new window using logical coordinates. Before showing it,
/// place its borderless client rectangle in physical pixels on the owner's monitor.
pub(super) fn place_hidden(window: &str, pos: Pos2, size: Vec2, owner_ppp: f32) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    video_page::own_window(window).is_some_and(|h| {
        // SAFETY: h belongs to this process; all dimensions are physical pixels.
        unsafe {
            SetWindowPos(
                h,
                None,
                (pos.x * owner_ppp).round() as i32,
                (pos.y * owner_ppp).round() as i32,
                (size.x * owner_ppp).round() as i32,
                (size.y * owner_ppp).round() as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        }
        .is_ok()
    })
}

/// Monitors in screen points.
pub(super) fn screens(monitors: &[MonitorInfo], ppp: f32) -> Vec<Rect> {
    monitors
        .iter()
        .map(|m| {
            Rect::from_min_size(
                pos2(m.x as f32 / ppp, m.y as f32 / ppp),
                vec2(m.width as f32 / ppp, m.height as f32 / ppp),
            )
        })
        .collect()
}

/// Draws the menu `items` in the window titled `window` next to `st.anchor`: under it (above
/// when there is no room), or beside it when `beside` (a vertical bar); always on the screen.
#[allow(clippy::too_many_arguments)]
pub(super) fn menu_window<T: Copy>(
    ctx: &egui::Context,
    p: &Palette,
    window: &str,
    st: &mut PopupState,
    heading: &str,
    items: &mut [MenuItem<T>],
    beside: bool,
    screens: &[Rect],
    owner: egui::ViewportId,
    owner_ppp: f32,
) -> MenuOut<T> {
    let measure = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::NOTHING);
    let text_w =
        |t: &str, f: egui::FontId| measure.layout_no_wrap(t.to_owned(), f, p.text).size().x;
    let mut widest = text_w(heading, theme::font::small());
    let mut h = HEADING;
    for it in items.iter() {
        match it {
            MenuItem::Button { text, .. } => {
                widest = widest.max(text_w(text, theme::font::body()));
                h += ROW;
            }
            MenuItem::Toggle { text, .. } => {
                widest = widest.max(text_w(text, theme::font::body()) + 22.0);
                h += ROW;
            }
            MenuItem::Slider { text, .. } => {
                widest = widest.max(text_w(text, theme::font::small()));
                h += SLIDER;
            }
            MenuItem::Separator => h += SEP,
        }
    }
    let w = (widest + 2.0 * PAD + 8.0).clamp(170.0, 440.0);
    // frame: 1 px line and 4 px margin all round
    let size = vec2(w + 10.0, h + 10.0);
    let a = st.anchor;
    let screen = screens
        .iter()
        .find(|s| s.contains(a.center()))
        .or(screens.first())
        .copied()
        .unwrap_or(Rect::EVERYTHING);
    let size = size.min(screen.size());
    let w = (size.x - 10.0).max(1.0);
    let pos = menu_pos(a, size, screen, beside);

    let vid = egui::ViewportId::from_hash_of(window);
    let builder = egui::ViewportBuilder::default()
        .with_title(window)
        .with_visible(st.excluded)
        .with_inner_size(size)
        .with_position(pos)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false);
    let owner_esc = ctx.input_for(owner, |i| i.key_pressed(egui::Key::Escape));
    let mut out = MenuOut {
        picked: None,
        close: false,
    };
    ctx.show_viewport_immediate(vid, builder, |vctx, _| {
        if !st.excluded {
            st.excluded = place_hidden(window, pos, size, owner_ppp)
                && (std::env::var_os("PHOSFRAME_BAR_SHOW").is_some()
                    || video_page::exclude_from_capture(window));
            if !st.excluded {
                out.close = st.opened.elapsed() >= Duration::from_secs(1);
                vctx.request_repaint_after(Duration::from_millis(32));
                return;
            }
            vctx.send_viewport_cmd(ViewportCommand::Visible(true));
            vctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        let (focused, esc, close_req) = vctx.input(|i| {
            (
                i.viewport().focused,
                i.key_pressed(egui::Key::Escape),
                i.viewport().close_requested(),
            )
        });
        let outside = outside_press(window);
        // A hidden or newly presented Windows viewport can report focus loss
        // while the desktop has no foreground HWND yet. Only a real next
        // foreground window confirms deactivation. Esc and pointer dismissal
        // remain available during that transition.
        let focused = if focused == Some(false) {
            use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
            // SAFETY: this reads the current foreground HWND without taking ownership.
            let foreground = unsafe { GetForegroundWindow() };
            (!foreground.0.is_null()).then(|| video_page::own_window(window) == Some(foreground))
        } else {
            focused
        };
        out.close |= lost_activation(st.focused, focused, outside);
        if out.close || owner_esc || esc || close_req {
            test_log(&format!("popup close {window} at {:?}: had_focus={} focus={focused:?} outside={outside} owner_esc={owner_esc} esc={esc} close_request={close_req}", st.opened.elapsed(), st.focused));
        }
        st.focused |= focused == Some(true);
        if focused != Some(true) {
            vctx.request_repaint_after(Duration::from_millis(50));
        }
        if owner_esc || esc {
            ctx.send_viewport_cmd_to(owner, ViewportCommand::Focus);
        }
        if owner_esc || esc || close_req {
            out.close = true;
        }
        let mut ui = egui::Ui::new(
            vctx.clone(),
            Id::unique(("popup-root", window)),
            egui::UiBuilder::new().max_rect(vctx.content_rect()),
        );
        egui::Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
            .inner_margin(egui::Margin::same(4))
            .show(&mut ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add_sized(
                    vec2(w, HEADING),
                    egui::Label::new(
                        egui::RichText::new(heading)
                            .font(theme::font::small())
                            .color(p.text3),
                    )
                    .halign(egui::Align::Min),
                );
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let w = ui.available_width().min(w);
                        for it in items.iter_mut() {
                            match it {
                                MenuItem::Separator => {
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(w, SEP), Sense::hover());
                                    ui.painter().hline(
                                        r.x_range().shrink(PAD / 2.0),
                                        r.center().y,
                                        Stroke::new(1.0, p.border),
                                    );
                                }
                                MenuItem::Button {
                                    text,
                                    selected,
                                    action,
                                } => {
                                    let (r, resp) =
                                        ui.allocate_exact_size(vec2(w, ROW), Sense::click());
                                    if !st.row_focused {
                                        resp.request_focus();
                                        st.row_focused = true;
                                    }
                                    let hot = resp.hovered() || resp.has_focus();
                                    if hot {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(3),
                                            p.raised,
                                        );
                                    }
                                    if *selected {
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(
                                                r.min + vec2(3.0, 6.0),
                                                vec2(3.0, ROW - 12.0),
                                            ),
                                            CornerRadius::ZERO,
                                            p.accent,
                                        );
                                    }
                                    let g = elided(
                                        ui,
                                        text,
                                        if hot || *selected { p.accent } else { p.text },
                                        w - 2.0 * PAD,
                                    );
                                    if g.elided {
                                        resp.clone().on_hover_text(&**text);
                                    }
                                    ui.painter().galley(
                                        pos2(r.left() + PAD, r.center().y - g.size().y / 2.0),
                                        g,
                                        p.text,
                                    );
                                    let s = *selected;
                                    resp.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::Role::Button,
                                            true,
                                            s,
                                            *text,
                                        )
                                    });
                                    widgets::focus_ring(ui, &resp, p);
                                    if resp.clicked() {
                                        out.picked = Some(*action);
                                    }
                                }
                                MenuItem::Toggle { text, on } => {
                                    let (r, resp) =
                                        ui.allocate_exact_size(vec2(w, ROW), Sense::click());
                                    let hot = resp.hovered() || resp.has_focus();
                                    if hot {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(3),
                                            p.raised,
                                        );
                                    }
                                    let b = Rect::from_center_size(
                                        r.left_center() + vec2(PAD + 6.0, 0.0),
                                        vec2(12.0, 12.0),
                                    );
                                    ui.painter().rect_stroke(
                                        b,
                                        CornerRadius::same(2),
                                        Stroke::new(1.2, if **on { p.accent } else { p.text2 }),
                                        StrokeKind::Inside,
                                    );
                                    if **on {
                                        ui.painter().rect_filled(
                                            b.shrink(3.0),
                                            CornerRadius::ZERO,
                                            p.accent,
                                        );
                                    }
                                    let g = elided(
                                        ui,
                                        text,
                                        if hot { p.accent } else { p.text },
                                        w - 2.0 * PAD - 20.0,
                                    );
                                    if g.elided {
                                        resp.clone().on_hover_text(&**text);
                                    }
                                    ui.painter().galley(
                                        pos2(
                                            r.left() + PAD + 20.0,
                                            r.center().y - g.size().y / 2.0,
                                        ),
                                        g,
                                        p.text,
                                    );
                                    let s = **on;
                                    resp.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::Role::CheckBox,
                                            true,
                                            s,
                                            *text,
                                        )
                                    });
                                    widgets::focus_ring(ui, &resp, p);
                                    if resp.clicked() {
                                        **on = !**on;
                                    }
                                }
                                MenuItem::Slider { text, value, range } => {
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                                    ui.painter().text(
                                        r.left_bottom() + vec2(PAD, -2.0),
                                        egui::Align2::LEFT_BOTTOM,
                                        &**text,
                                        theme::font::small(),
                                        p.text3,
                                    );
                                    let (r, _) = ui.allocate_exact_size(
                                        vec2(w, SLIDER - 20.0),
                                        Sense::hover(),
                                    );
                                    let inner = r.shrink2(vec2(PAD, 4.0));
                                    let mut child =
                                        ui.new_child(egui::UiBuilder::new().max_rect(inner));
                                    child.spacing_mut().slider_width = inner.width();
                                    let resp = child.add(
                                        egui::Slider::new(&mut **value, range.clone())
                                            .show_value(false),
                                    );
                                    widgets::name(&resp, text);
                                }
                            }
                        }
                    });
            });
    });
    out
}

/// A one-line label cut to `max_w` with "…" (a long profile name must not run out of the menu;
/// its full text stays the item's accessible name).
fn elided(ui: &egui::Ui, text: &str, color: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), theme::font::body(), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
    ui.painter().layout_job(job)
}

/// Where a menu of `size` goes for the anchor `a` (all in screen points): under it (above when
/// there is no room below), or right of it when `beside` (left when there is no room on the
/// right), and always inside `screen`.
pub(super) fn menu_pos(a: Rect, size: Vec2, screen: Rect, beside: bool) -> Pos2 {
    const GAP: f32 = 4.0;
    let (mut x, mut y);
    if beside {
        x = a.right() + GAP;
        if x + size.x > screen.right() {
            x = a.left() - GAP - size.x;
        }
        y = a.top();
    } else {
        y = a.bottom() + GAP;
        if y + size.y > screen.bottom() {
            y = a.top() - GAP - size.y;
        }
        x = a.left();
    }
    x = x.min(screen.right() - size.x).max(screen.left());
    y = y.min(screen.bottom() - size.y).max(screen.top());
    pos2(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_loss_closes_both_focused_and_never_activated_menus() {
        assert!(lost_activation(true, Some(false), false));
        assert!(!lost_activation(false, Some(false), false));
        for focus in [Some(false), None, Some(true)] {
            assert!(lost_activation(false, focus, true));
        }
        assert!(!lost_activation(false, Some(true), false));
    }

    #[test]
    fn pin_fits_at_all_work_area_corners() {
        let work = Rect::from_min_max(pos2(-1920.0, 80.0), pos2(0.0, 1040.0));
        let size = vec2(680.0, 430.0);
        for at in [
            work.left_top(),
            work.right_top(),
            work.left_bottom(),
            work.right_bottom(),
        ] {
            let pos = menu_pos(Rect::from_min_size(at, Vec2::ZERO), size, work, false);
            assert!(work.contains_rect(Rect::from_min_size(pos, size)));
        }
    }

    #[test]
    fn menus_stay_on_the_screen() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        let size = vec2(200.0, 300.0);
        // bar at the top: under the button
        let a = Rect::from_min_size(pos2(500.0, 10.0), vec2(32.0, 32.0));
        assert_eq!(menu_pos(a, size, screen, false), pos2(500.0, 46.0));
        // bar at the bottom: above the button
        let a = Rect::from_min_size(pos2(500.0, 1040.0), vec2(32.0, 32.0));
        assert_eq!(menu_pos(a, size, screen, false), pos2(500.0, 736.0));
        // right edge: pulled back onto the screen
        let a = Rect::from_min_size(pos2(1900.0, 10.0), vec2(20.0, 32.0));
        assert_eq!(menu_pos(a, size, screen, false).x, 1720.0);
        // vertical bar on the right edge: left of the button
        let a = Rect::from_min_size(pos2(1880.0, 500.0), vec2(32.0, 32.0));
        assert_eq!(menu_pos(a, size, screen, true), pos2(1676.0, 500.0));
        // vertical bar near the bottom: pulled up
        let a = Rect::from_min_size(pos2(0.0, 1000.0), vec2(32.0, 32.0));
        assert_eq!(menu_pos(a, size, screen, true), pos2(36.0, 780.0));
        // a point (right click on a small pin): at the pointer
        let a = Rect::from_min_size(pos2(300.0, 200.0), Vec2::ZERO);
        assert_eq!(menu_pos(a, size, screen, false), pos2(300.0, 204.0));
    }
}
