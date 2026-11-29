use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;

use crate::core::ScrollMetrics;
use crate::engine::web_tab::WebTab;
use crate::ui::axis_bar::{AxisBar, WeakAxisBar};

const WHEEL_STEP_PX: f64 = 120.0;
const EDGE_REVEAL_PX: f64 = 20.0;

/// Wraps a [`WebTab`]'s `WebView` with auto-hiding, hover-expanding GTK4
/// overlay scrollbars and smooth discrete mouse-wheel scrolling.
#[derive(Clone)]
pub struct PageOverlay {
    overlay: gtk::Overlay,
    v_bar: AxisBar,
    h_bar: AxisBar,
    bottom_inset: Rc<Cell<i32>>,
    last_metrics: Rc<RefCell<Option<ScrollMetrics>>>,
}

/// Non-owning handle used by `UserContentManager` callbacks to avoid cycles.
#[derive(Clone)]
pub struct WeakPageOverlay {
    v_bar: WeakAxisBar,
    h_bar: WeakAxisBar,
    bottom_inset: Rc<Cell<i32>>,
    last_metrics: Rc<RefCell<Option<ScrollMetrics>>>,
}

impl WeakPageOverlay {
    pub fn update_metrics(&self, m: &ScrollMetrics) {
        *self.last_metrics.borrow_mut() = Some(*m);
        let inset = f64::from(self.bottom_inset.get().max(0));
        let max_scroll_y = (m.scroll_h - m.view_h).max(0.0);
        let eff_view_h = (m.view_h - inset).max(1.0);
        let eff_total_h = eff_view_h + max_scroll_y;
        if let Some(v) = self.v_bar.upgrade() {
            v.update(m.y, eff_view_h, eff_total_h, max_scroll_y > 1.0);
        }
        if let Some(h) = self.h_bar.upgrade() {
            h.update(m.x, m.view_w, m.scroll_w, m.is_h_scrollable());
        }
    }

    /// Shrink the page overlay scrollbars above a docked bottom panel (e.g. DevTools).
    pub fn set_bottom_inset(&self, height: i32) {
        let clamped = height.max(0);
        self.bottom_inset.set(clamped);
        if let Some(v) = self.v_bar.upgrade() {
            v.bar.set_margin_bottom(clamped);
        }
        if let Some(h) = self.h_bar.upgrade() {
            h.bar.set_margin_bottom(clamped);
        }
        let metrics = *self.last_metrics.borrow();
        if let Some(m) = metrics {
            self.update_metrics(&m);
        }
    }
}

impl PageOverlay {
    pub fn new(web_tab: &WebTab) -> Self {
        let overlay = gtk::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_vexpand(true);
        overlay.set_child(Some(web_tab.view()));

        let v_bar = AxisBar::new(gtk::Orientation::Vertical, web_tab.downgrade());
        let h_bar = AxisBar::new(gtk::Orientation::Horizontal, web_tab.downgrade());
        overlay.add_overlay(&v_bar.bar);
        overlay.add_overlay(&h_bar.bar);

        let bottom_inset = Rc::new(Cell::new(0i32));
        let pointer_pos = Rc::new(Cell::new((0.0_f64, 0.0_f64)));

        // Reveal overlay scrollbar only within the shrunk page region above any docked DevTools.
        let edge_motion = gtk::EventControllerMotion::new();
        let (ov_w, v_w, h_w) = (overlay.downgrade(), v_bar.downgrade(), h_bar.downgrade());
        let (inset_m, ptr_m) = (bottom_inset.clone(), pointer_pos.clone());
        edge_motion.connect_motion(move |_, x, y| {
            ptr_m.set((x, y));
            let Some(ov) = ov_w.upgrade() else { return };
            let (w, page_h) = (
                f64::from(ov.width()),
                f64::from(ov.height() - inset_m.get()),
            );
            if w - x <= EDGE_REVEAL_PX
                && y < page_h
                && let Some(v) = v_w.upgrade()
            {
                v.reveal();
            }
            if page_h - y <= EDGE_REVEAL_PX
                && y <= page_h
                && let Some(hb) = h_w.upgrade()
            {
                hb.reveal();
            }
        });
        overlay.add_controller(edge_motion);

        // Route wheel scrolling to DevTools when the pointer is over the docked panel,
        // and smooth-scroll the root page otherwise.
        let scroll_ctrl =
            gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        scroll_ctrl.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (tab_weak, ov_s, inset_s, ptr_s) = (
            web_tab.downgrade(),
            overlay.downgrade(),
            bottom_inset.clone(),
            pointer_pos,
        );
        scroll_ctrl.connect_scroll(move |ctrl, dx, dy| {
            let Some(tab) = tab_weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let inset = inset_s.get();
            let (px, py) = ptr_s.get();
            if inset > 0
                && let Some(ov) = ov_s.upgrade()
                && py >= f64::from(ov.height() - inset)
            {
                let scale = if ctrl.unit() == gdk::ScrollUnit::Wheel {
                    60.0
                } else {
                    1.0
                };
                tab.scroll_devtools(px, py, dx * scale, dy * scale);
                return glib::Propagation::Stop;
            }
            if ctrl.unit() == gdk::ScrollUnit::Wheel {
                tab.smooth_scroll_by(dx * WHEEL_STEP_PX, dy * WHEEL_STEP_PX);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        overlay.add_controller(scroll_ctrl);

        Self {
            overlay,
            v_bar,
            h_bar,
            bottom_inset,
            last_metrics: Rc::new(RefCell::new(None)),
        }
    }

    pub fn widget(&self) -> &gtk::Overlay {
        &self.overlay
    }

    pub fn downgrade(&self) -> WeakPageOverlay {
        WeakPageOverlay {
            v_bar: self.v_bar.downgrade(),
            h_bar: self.h_bar.downgrade(),
            bottom_inset: self.bottom_inset.clone(),
            last_metrics: self.last_metrics.clone(),
        }
    }
}
