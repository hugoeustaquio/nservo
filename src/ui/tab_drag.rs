use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::gdk;
use gtk::prelude::*;

use crate::core::resolve_drop_index;

const DRAG_SCROLL_EDGE_PX: f64 = 28.0;
const DRAG_SCROLL_STEP_PX: f64 = 18.0;

/// Coordinates GTK4 drag-and-drop tab reordering and drop-slot highlights.
#[derive(Clone)]
pub(super) struct TabDragState {
    dragging_from: Rc<Cell<Option<usize>>>,
    indicator: Rc<Cell<Option<(usize, bool)>>>,
    buttons: Rc<RefCell<Vec<gtk::Button>>>,
    tabs_box: gtk::Box,
    adj: gtk::Adjustment,
    on_move: Rc<dyn Fn(usize, usize)>,
}

impl TabDragState {
    pub(super) fn new(
        buttons: Rc<RefCell<Vec<gtk::Button>>>,
        tabs_box: gtk::Box,
        adj: gtk::Adjustment,
        on_move: Rc<dyn Fn(usize, usize)>,
    ) -> Self {
        Self {
            dragging_from: Rc::new(Cell::new(None)),
            indicator: Rc::new(Cell::new(None)),
            buttons,
            tabs_box,
            adj,
            on_move,
        }
    }

    /// Attach a single drop target to the tab container so drags move smoothly across
    /// buttons, gaps, and trailing empty space without hover flicker.
    pub(super) fn wire_drop_target(&self) {
        let drop = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);

        let enter_state = self.clone();
        drop.connect_enter(move |_, x, _| enter_state.handle_hover(x));

        let motion_state = self.clone();
        drop.connect_motion(move |_, x, _| motion_state.handle_hover(x));

        let leave_state = self.clone();
        drop.connect_leave(move |_| leave_state.clear_indicator());

        let drop_state = self.clone();
        drop.connect_drop(move |_, value, x, _| drop_state.handle_drop(value, x));

        self.tabs_box.add_controller(drop);
    }

    /// Attach a drag source to the tab button at slot `idx`.
    pub(super) fn attach_drag_source(&self, button: &gtk::Button, idx: usize) {
        let source = gtk::DragSource::new();
        source.set_actions(gdk::DragAction::MOVE);
        source.connect_prepare(move |_, _, _| {
            Some(gdk::ContentProvider::for_value(&(idx as u32).to_value()))
        });

        let begin_state = self.clone();
        let begin_btn = button.clone();
        source.connect_drag_begin(move |src, _| {
            begin_state.dragging_from.set(Some(idx));
            begin_btn.add_css_class("tab-dragging");
            let paintable = gtk::WidgetPaintable::new(Some(&begin_btn));
            src.set_icon(
                Some(&paintable),
                begin_btn.width() / 2,
                begin_btn.height() / 2,
            );
        });

        let end_state = self.clone();
        let end_btn = button.clone();
        source.connect_drag_end(move |_, _, _| {
            end_state.finish_drag(&end_btn);
        });

        let cancel_state = self.clone();
        let cancel_btn = button.clone();
        source.connect_drag_cancel(move |_, _, _| {
            cancel_state.finish_drag(&cancel_btn);
            false
        });

        button.add_controller(source);
    }

    fn finish_drag(&self, button: &gtk::Button) {
        self.dragging_from.set(None);
        button.remove_css_class("tab-dragging");
        self.clear_indicator();
    }

    fn handle_hover(&self, x: f64) -> gdk::DragAction {
        let Some(from) = self.dragging_from.get() else {
            return gdk::DragAction::empty();
        };
        self.auto_scroll(x);
        self.update_indicator(from, x);
        gdk::DragAction::MOVE
    }

    fn handle_drop(&self, value: &gtk::glib::Value, x: f64) -> bool {
        self.clear_indicator();
        let from = value
            .get::<u32>()
            .ok()
            .map(|v| v as usize)
            .or_else(|| self.dragging_from.get());
        let Some(from) = from else {
            return false;
        };
        let len = self.buttons.borrow().len();
        let slot = self.compute_insert_slot(x);
        if let Some(to) = resolve_drop_index(from, slot, len) {
            (self.on_move)(from, to);
            return true;
        }
        false
    }

    fn compute_insert_slot(&self, x: f64) -> usize {
        let buttons = self.buttons.borrow();
        for (idx, btn) in buttons.iter().enumerate() {
            if let Some(bounds) = btn.compute_bounds(&self.tabs_box) {
                let mid = f64::from(bounds.x()) + f64::from(bounds.width()) / 2.0;
                if x < mid {
                    return idx;
                }
            }
        }
        buttons.len()
    }

    fn update_indicator(&self, from: usize, x: f64) {
        let len = self.buttons.borrow().len();
        let slot = self.compute_insert_slot(x);
        let next = resolve_drop_index(from, slot, len).map(|_| {
            if slot < len {
                (slot, false)
            } else {
                (len - 1, true)
            }
        });
        if self.indicator.get() == next {
            return;
        }
        self.clear_indicator();
        if let Some((idx, is_after)) = next
            && let Some(btn) = self.buttons.borrow().get(idx)
        {
            btn.add_css_class(if is_after {
                "tab-drop-after"
            } else {
                "tab-drop-before"
            });
            self.indicator.set(Some((idx, is_after)));
        }
    }

    fn clear_indicator(&self) {
        if let Some((idx, _)) = self.indicator.take()
            && let Some(btn) = self.buttons.borrow().get(idx)
        {
            btn.remove_css_class("tab-drop-before");
            btn.remove_css_class("tab-drop-after");
        }
    }

    fn auto_scroll(&self, x: f64) {
        let page = self.adj.page_size();
        let max_val = (self.adj.upper() - page).max(0.0);
        if page <= 0.0 || max_val <= 1.0 {
            return;
        }
        let view_left = self.adj.value();
        let view_right = view_left + page;
        if x < view_left + DRAG_SCROLL_EDGE_PX {
            self.adj
                .set_value((view_left - DRAG_SCROLL_STEP_PX).max(0.0));
        } else if x > view_right - DRAG_SCROLL_EDGE_PX {
            self.adj
                .set_value((view_left + DRAG_SCROLL_STEP_PX).min(max_val));
        }
    }
}
