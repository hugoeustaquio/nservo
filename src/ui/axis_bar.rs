use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

use crate::engine::web_tab::WeakWebTab;

const HIDE_DELAY: Duration = Duration::from_millis(1200);

#[derive(Clone)]
pub(super) struct AxisBar {
    pub(super) bar: gtk::Scrollbar,
    adj: gtk::Adjustment,
    scrollable: Rc<Cell<bool>>,
    hovered: Rc<Cell<bool>>,
    syncing: Rc<Cell<bool>>,
    hide_gen: Rc<Cell<u64>>,
}

impl AxisBar {
    pub(super) fn new(orientation: gtk::Orientation, tab_weak: WeakWebTab) -> Self {
        let adj = gtk::Adjustment::new(0.0, 0.0, 1.0, 40.0, 1.0, 1.0);
        let bar = gtk::Scrollbar::new(orientation, Some(&adj));
        bar.add_css_class("page-scrollbar");
        bar.set_can_focus(false);
        bar.set_visible(false);
        let (halign, valign) = match orientation {
            gtk::Orientation::Vertical => (gtk::Align::End, gtk::Align::Fill),
            _ => (gtk::Align::Fill, gtk::Align::End),
        };
        bar.set_halign(halign);
        bar.set_valign(valign);

        let axis = Self {
            bar,
            adj,
            scrollable: Rc::new(Cell::new(false)),
            hovered: Rc::new(Cell::new(false)),
            syncing: Rc::new(Cell::new(false)),
            hide_gen: Rc::new(Cell::new(0)),
        };

        // Dragging or clicking the GTK4 scrollbar scrolls the page 1:1.
        let syncing = axis.syncing.clone();
        let is_vertical = orientation == gtk::Orientation::Vertical;
        let reveal_bar = axis.bar.downgrade();
        let reveal_hovered = axis.hovered.clone();
        let reveal_gen = axis.hide_gen.clone();
        axis.adj.connect_value_changed(move |adj| {
            if syncing.get() {
                return;
            }
            reveal_weak(&reveal_bar, &reveal_hovered, &reveal_gen);
            if let Some(tab) = tab_weak.upgrade() {
                if is_vertical {
                    tab.jump_scroll_y(adj.value());
                } else {
                    tab.jump_scroll_x(adj.value());
                }
            }
        });

        // Hovering over the scrollbar expands it and keeps it visible.
        let motion = gtk::EventControllerMotion::new();
        let bar_enter = axis.bar.downgrade();
        let hovered_enter = axis.hovered.clone();
        let gen_enter = axis.hide_gen.clone();
        motion.connect_enter(move |_, _, _| {
            hovered_enter.set(true);
            gen_enter.set(gen_enter.get().wrapping_add(1));
            if let Some(bar) = bar_enter.upgrade() {
                bar.add_css_class("visible");
                bar.add_css_class("hovering");
            }
        });

        let bar_leave = axis.bar.downgrade();
        let hovered_leave = axis.hovered.clone();
        let gen_leave = axis.hide_gen.clone();
        motion.connect_leave(move |_| {
            hovered_leave.set(false);
            if let Some(bar) = bar_leave.upgrade() {
                bar.remove_css_class("hovering");
                schedule_hide(&bar, &hovered_leave, &gen_leave);
            }
        });
        axis.bar.add_controller(motion);

        axis
    }

    pub(super) fn update(&self, value: f64, view_size: f64, total_size: f64, scrollable: bool) {
        self.scrollable.set(scrollable);
        if !scrollable {
            self.bar.set_visible(false);
            self.bar.remove_css_class("visible");
            return;
        }
        let changed = (self.adj.value() - value).abs() > 0.5;
        self.syncing.set(true);
        self.adj.configure(
            value.clamp(0.0, (total_size - view_size).max(0.0)),
            0.0,
            total_size,
            40.0,
            (view_size * 0.9).max(1.0),
            view_size.max(1.0),
        );
        self.syncing.set(false);
        self.bar.set_visible(true);
        if changed || self.hovered.get() {
            self.reveal();
        }
    }

    pub(super) fn reveal(&self) {
        if !self.scrollable.get() {
            return;
        }
        self.bar.add_css_class("visible");
        schedule_hide(&self.bar, &self.hovered, &self.hide_gen);
    }

    pub(super) fn downgrade(&self) -> WeakAxisBar {
        WeakAxisBar {
            bar: self.bar.downgrade(),
            adj: self.adj.downgrade(),
            scrollable: self.scrollable.clone(),
            hovered: self.hovered.clone(),
            syncing: self.syncing.clone(),
            hide_gen: self.hide_gen.clone(),
        }
    }
}

#[derive(Clone)]
pub(super) struct WeakAxisBar {
    bar: glib::WeakRef<gtk::Scrollbar>,
    adj: glib::WeakRef<gtk::Adjustment>,
    scrollable: Rc<Cell<bool>>,
    hovered: Rc<Cell<bool>>,
    syncing: Rc<Cell<bool>>,
    hide_gen: Rc<Cell<u64>>,
}

impl WeakAxisBar {
    pub(super) fn upgrade(&self) -> Option<AxisBar> {
        Some(AxisBar {
            bar: self.bar.upgrade()?,
            adj: self.adj.upgrade()?,
            scrollable: self.scrollable.clone(),
            hovered: self.hovered.clone(),
            syncing: self.syncing.clone(),
            hide_gen: self.hide_gen.clone(),
        })
    }
}

fn reveal_weak(
    bar_weak: &glib::WeakRef<gtk::Scrollbar>,
    hovered: &Rc<Cell<bool>>,
    hide_gen: &Rc<Cell<u64>>,
) {
    if let Some(bar) = bar_weak.upgrade() {
        bar.add_css_class("visible");
        schedule_hide(&bar, hovered, hide_gen);
    }
}

fn schedule_hide(bar: &gtk::Scrollbar, hovered: &Rc<Cell<bool>>, hide_gen: &Rc<Cell<u64>>) {
    let next_gen = hide_gen.get().wrapping_add(1);
    hide_gen.set(next_gen);

    let bar_weak = bar.downgrade();
    let hovered = hovered.clone();
    let hide_gen = hide_gen.clone();
    glib::timeout_add_local_once(HIDE_DELAY, move || {
        if hide_gen.get() != next_gen || hovered.get() {
            return;
        }
        if let Some(bar) = bar_weak.upgrade() {
            bar.remove_css_class("visible");
        }
    });
}
