use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;

use crate::ui::command_bar::CommandBar;
use crate::ui::tab_bar::TabBar;
use crate::ui::tab_view::{TabView, TabViewCallbacks};
use crate::ui::window::BrowserWindow;

pub(super) type WindowSlot = Rc<RefCell<Option<Rc<BrowserWindow>>>>;

pub(super) fn get_ctrl(slot: &WindowSlot) -> Option<Rc<BrowserWindow>> {
    slot.borrow().clone()
}

pub(super) fn build_tab_bar(slot: &WindowSlot) -> TabBar {
    let (s_sel, s_close, s_move) = (slot.clone(), slot.clone(), slot.clone());
    TabBar::new(
        move |index| {
            if let Some(ctrl) = get_ctrl(&s_sel) {
                ctrl.exit_hint_mode_if_active();
                ctrl.tab_view.select_index(index);
            }
        },
        move |index| {
            if let Some(ctrl) = get_ctrl(&s_close) {
                ctrl.exit_hint_mode_if_active();
                if !ctrl.tab_view.close_tab_at(index) {
                    ctrl.window.close();
                }
            }
        },
        move |from, to| {
            if let Some(ctrl) = get_ctrl(&s_move) {
                ctrl.exit_hint_mode_if_active();
                ctrl.tab_view.move_tab(from, to);
            }
        },
    )
}

pub(super) fn build_command_bar(slot: &WindowSlot) -> CommandBar {
    let (s_sub, s_cmp) = (slot.clone(), slot.clone());
    CommandBar::new(
        move |raw| {
            if let Some(c) = get_ctrl(&s_sub) {
                c.submit_prompt(&raw);
            }
        },
        move || {
            get_ctrl(&s_cmp)
                .map(|c| c.load_completion_sources())
                .unwrap_or_default()
        },
    )
}

pub(super) fn build_tab_view(slot: &WindowSlot) -> TabView {
    let (s_ch, s_pop, s_hint) = (slot.clone(), slot.clone(), slot.clone());
    let (s_srch, s_cfg, s_hist, s_nav) = (slot.clone(), slot.clone(), slot.clone(), slot.clone());
    TabView::new(TabViewCallbacks {
        on_state_changed: Rc::new(move || {
            if let Some(c) = get_ctrl(&s_ch) {
                c.sync_chrome();
            }
        }),
        on_popup_url: Rc::new(move |url| {
            if let Some(c) = get_ctrl(&s_pop) {
                c.tab_view.open_url_in_new_tab(&url);
            }
        }),
        on_hint_event: Rc::new(move |id, ev| {
            if let Some(c) = get_ctrl(&s_hint) {
                c.handle_hint_event(id, ev);
            }
        }),
        on_search_event: Rc::new(move |id, ev| {
            if let Some(c) = get_ctrl(&s_srch) {
                c.handle_search_event(id, ev);
            }
        }),
        on_config_event: Rc::new(move |id, ev| {
            if let Some(c) = get_ctrl(&s_cfg) {
                c.handle_config_event(id, ev);
            }
        }),
        on_history_sync: Rc::new(move |sync| {
            if let Some(c) = get_ctrl(&s_hist) {
                c.history.handle_sync(sync);
            }
        }),
        on_navigation: Rc::new(move |id| {
            if let Some(c) = get_ctrl(&s_nav) {
                c.handle_navigation(id);
            }
        }),
    })
}
