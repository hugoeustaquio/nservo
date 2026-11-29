use std::cell::RefCell;
use std::rc::Rc;

use servo_gtk::LoadEvent;

use crate::core::{
    HistorySync, TabModel, parse_config_message, parse_hint_message, parse_scroll_metrics,
    parse_search_message,
};
use crate::engine::config_page::{CONFIG_MESSAGE_HANDLER, CONFIG_PAGE_URL};
use crate::engine::devtools_js::{
    DEVTOOLS_MESSAGE_HANDLER, DevtoolsMessage, parse_devtools_message,
};
use crate::engine::hints_js::HINT_MESSAGE_HANDLER;
use crate::engine::scroll::SCROLL_MESSAGE_HANDLER;
use crate::engine::search_js::SEARCH_MESSAGE_HANDLER;
use crate::engine::web_tab::WebTab;
use crate::ui::page_overlay::WeakPageOverlay;
use crate::ui::tab_view::TabViewCallbacks;

/// Connect Servo `WebView` and `UserContentManager` signals for a tab.
pub(super) fn wire_tab_signals(
    id: u64,
    web_tab: &WebTab,
    overlay_weak: WeakPageOverlay,
    model: &Rc<RefCell<TabModel>>,
    callbacks: &TabViewCallbacks,
) {
    let view = web_tab.view();

    let (m, on_change, on_nav, on_hist, tab_weak) = (
        model.clone(),
        callbacks.on_state_changed.clone(),
        callbacks.on_navigation.clone(),
        callbacks.on_history_sync.clone(),
        web_tab.downgrade(),
    );
    view.connect_uri_notify(move |v| {
        let Some(tab) = tab_weak.upgrade() else {
            return;
        };
        let Some(uri) = v.uri() else { return };
        if !tab.accept_uri_change(&uri) {
            return;
        }
        let title = v.title().unwrap_or_default();
        on_hist(HistorySync::Visit {
            url: uri.clone(),
            title,
        });
        let changed = m.borrow_mut().update_url(id, uri);
        on_change();
        if tab.is_ready() && changed {
            on_nav(id);
        }
    });

    let (m, on_change, on_hist) = (
        model.clone(),
        callbacks.on_state_changed.clone(),
        callbacks.on_history_sync.clone(),
    );
    view.connect_title_notify(move |v| {
        let title = v.title().unwrap_or_default();
        if let Some(url) = v.uri() {
            on_hist(HistorySync::Title {
                url,
                title: title.clone(),
            });
        }
        m.borrow_mut().update_title(id, title);
        on_change();
    });

    let (m, on_change, on_nav, on_hist, tab_weak, ov_load) = (
        model.clone(),
        callbacks.on_state_changed.clone(),
        callbacks.on_navigation.clone(),
        callbacks.on_history_sync.clone(),
        web_tab.downgrade(),
        overlay_weak.clone(),
    );
    view.connect_load_changed(move |v, event| {
        let Some(tab) = tab_weak.upgrade() else {
            return;
        };
        if matches!(event, LoadEvent::Started) {
            ov_load.set_bottom_inset(0);
        }
        if matches!(event, LoadEvent::Finished) {
            if tab.on_load_finished(v.uri().as_deref()) {
                return;
            }
            if let Some(url) = v.uri() {
                on_hist(HistorySync::Visit {
                    url,
                    title: v.title().unwrap_or_default(),
                });
            }
        }
        let loading = matches!(event, LoadEvent::Started);
        m.borrow_mut().set_loading(id, loading);
        on_change();
        if loading && tab.is_ready() {
            on_nav(id);
        }
    });

    let on_change = callbacks.on_state_changed.clone();
    view.connect_zoom_level_notify(move |_| on_change());

    let on_popup = callbacks.on_popup_url.clone();
    view.connect_create_web_view(move |_, url| on_popup(url.to_string()));

    let on_hint = callbacks.on_hint_event.clone();
    let on_search = callbacks.on_search_event.clone();
    let on_config = callbacks.on_config_event.clone();
    let model_cfg = model.clone();
    let tab_weak_dt = web_tab.downgrade();
    web_tab
        .user_content()
        .connect_script_message_received(move |_, name, body| {
            if name == HINT_MESSAGE_HANDLER
                && let Some(event) = parse_hint_message(body)
            {
                on_hint(id, event);
            } else if name == DEVTOOLS_MESSAGE_HANDLER
                && let Some(msg) = parse_devtools_message(body)
            {
                match msg {
                    DevtoolsMessage::Eval(code) => {
                        if let Some(tab) = tab_weak_dt.upgrade() {
                            tab.eval_devtools(&code);
                        }
                    }
                    DevtoolsMessage::DockHeight(h) => overlay_weak.set_bottom_inset(h),
                }
            } else if name == SEARCH_MESSAGE_HANDLER
                && let Some(event) = parse_search_message(body)
            {
                on_search(id, event);
            } else if name == CONFIG_MESSAGE_HANDLER
                && model_cfg
                    .borrow()
                    .tabs()
                    .iter()
                    .any(|t| t.id == id && t.url == CONFIG_PAGE_URL)
                && let Some(event) = parse_config_message(body)
            {
                on_config(id, event);
            } else if name == SCROLL_MESSAGE_HANDLER
                && let Some(metrics) = parse_scroll_metrics(body)
            {
                overlay_weak.update_metrics(&metrics);
            }
        });
}
