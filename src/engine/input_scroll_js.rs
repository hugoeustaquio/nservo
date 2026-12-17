/// UserScript injected into every page load to keep the active caret visible
/// inside single-line `<input>` text boxes when the text exceeds box width.
///
/// Upstream Servo styles textual `<input>` elements as horizontal scroll
/// containers (`overflow: hidden !important`), so `scrollWidth` and
/// `scrollLeft` work natively, but Servo does not yet auto-scroll the input's
/// `scrollLeft` as the user types or moves the caret. This polyfill listens
/// for input, selection, focus, keyboard, and mouse events in capture phase
/// and updates `el.scrollLeft` using font-calibrated caret measurements.
pub fn input_scroll_init_script() -> &'static str {
    r#"(function() {
  if (window.__nservoSyncInputScroll) return;

  var measureCtx = null;
  var measureFailed = false;

  function getMeasureCtx() {
    if (measureCtx || measureFailed) return measureCtx;
    try {
      var canvas = document.createElement('canvas');
      measureCtx = canvas && canvas.getContext ? canvas.getContext('2d') : null;
      if (!measureCtx) measureFailed = true;
    } catch (_) {
      measureFailed = true;
    }
    return measureCtx;
  }

  function isTextualInput(el) {
    if (!el || !el.tagName || el.tagName.toLowerCase() !== 'input') return false;
    var type = (el.type || 'text').toLowerCase();
    return (
      type === 'text' ||
      type === 'search' ||
      type === 'url' ||
      type === 'tel' ||
      type === 'password' ||
      type === 'email' ||
      type === 'number'
    );
  }

  function computedFont(cs) {
    if (!cs) return '';
    if (cs.font) return cs.font;
    return (
      (cs.fontStyle || 'normal') + ' ' +
      (cs.fontVariant || 'normal') + ' ' +
      (cs.fontWeight || 'normal') + ' ' +
      (cs.fontSize || '16px') + ' ' +
      (cs.fontFamily || 'sans-serif')
    );
  }

  function measureCaretRatio(el, val, caret, cs) {
    if (caret <= 0 || val.length === 0) return 0;
    if (caret >= val.length) return 1;

    var ctx = getMeasureCtx();
    if (ctx) {
      try {
        var fontStr = computedFont(cs);
        if (fontStr) ctx.font = fontStr;
        var type = (el.type || 'text').toLowerCase();
        var display = type === 'password' ? '\u25CF'.repeat(val.length) : val;
        if (cs && cs.textTransform === 'uppercase') display = display.toUpperCase();
        else if (cs && cs.textTransform === 'lowercase') display = display.toLowerCase();
        var fullW = ctx.measureText(display).width;
        if (fullW > 0 && isFinite(fullW)) {
          var beforeW = ctx.measureText(display.slice(0, caret)).width;
          if (isFinite(beforeW)) {
            return Math.max(0, Math.min(1, beforeW / fullW));
          }
        }
      } catch (_) {}
    }

    return Math.max(0, Math.min(1, caret / val.length));
  }

  function syncInputScroll(el, assumeEndIfNoSelection) {
    if (!isTextualInput(el)) return;

    var clientW = el.clientWidth || 0;
    var scrollW = el.scrollWidth || 0;
    if (clientW <= 0) return;

    var maxScroll = Math.max(0, scrollW - clientW);
    if (maxScroll <= 0) {
      if (el.scrollLeft !== 0) el.scrollLeft = 0;
      return;
    }

    var val = el.value || '';
    if (val.length === 0) {
      if (el.scrollLeft !== 0) el.scrollLeft = 0;
      return;
    }

    var caret = null;
    try {
      if (typeof el.selectionStart === 'number' && typeof el.selectionEnd === 'number') {
        caret = el.selectionDirection === 'backward' ? el.selectionStart : el.selectionEnd;
      }
    } catch (_) {}

    if (caret === null) {
      if (!assumeEndIfNoSelection) return;
      caret = val.length;
    }
    caret = Math.max(0, Math.min(caret, val.length));

    var cs = null;
    try {
      cs = window.getComputedStyle ? window.getComputedStyle(el) : null;
    } catch (_) {}
    if (cs && cs.direction === 'rtl') return;

    var padL = cs ? (parseFloat(cs.paddingLeft) || 0) : 0;
    var padR = cs ? (parseFloat(cs.paddingRight) || 0) : 0;
    if (padL < 0) padL = 0;
    if (padR < 0) padR = 0;

    var ratio = measureCaretRatio(el, val, caret, cs);
    var textWidth = Math.max(0, scrollW - padL);
    var caretX = padL + ratio * textWidth;

    var cur = Math.max(0, Math.min(maxScroll, el.scrollLeft || 0));
    var maxInset = clientW * 0.25;
    var insetL = Math.min(Math.max(2, padL), maxInset);
    var insetR = Math.min(Math.max(2, Math.min(padR, 8)), maxInset);
    var leftContext = Math.max(insetL, Math.min(32, clientW * 0.2));

    var target = cur;
    if (caretX > cur + clientW - insetR) {
      target = caretX - (clientW - insetR);
    } else if (caretX < cur + insetL) {
      target = caretX - leftContext;
    }

    target = Math.max(0, Math.min(maxScroll, Math.round(target)));
    if (Math.abs(target - cur) >= 1) {
      el.scrollLeft = target;
    }
  }

  function resolveTarget(ev) {
    if (ev && typeof ev.composedPath === 'function') {
      try {
        var path = ev.composedPath();
        if (path && path.length > 0 && path[0] && path[0].tagName) {
          return path[0];
        }
      } catch (_) {}
    }
    var t = ev && ev.target;
    return t && t.tagName ? t : document.activeElement;
  }

  document.addEventListener('input', function(ev) {
    syncInputScroll(resolveTarget(ev), true);
  }, true);

  document.addEventListener('selectionchange', function(ev) {
    syncInputScroll(resolveTarget(ev), false);
  }, true);

  document.addEventListener('focus', function(ev) {
    var t = resolveTarget(ev);
    if (!isTextualInput(t)) return;
    syncInputScroll(t, false);
    setTimeout(function() { syncInputScroll(t, false); }, 0);
  }, true);

  document.addEventListener('keydown', function(ev) {
    var t = resolveTarget(ev);
    if (!isTextualInput(t)) return;
    var k = ev.key;
    if (
      k === 'ArrowLeft' ||
      k === 'ArrowRight' ||
      k === 'Home' ||
      k === 'End' ||
      k === 'Backspace' ||
      k === 'Delete'
    ) {
      setTimeout(function() { syncInputScroll(t, false); }, 0);
    }
  }, true);

  document.addEventListener('keyup', function(ev) {
    syncInputScroll(resolveTarget(ev), false);
  }, true);

  document.addEventListener('mouseup', function(ev) {
    syncInputScroll(resolveTarget(ev), false);
  }, true);

  window.__nservoSyncInputScroll = function(el, assumeEnd) {
    syncInputScroll(el || document.activeElement, !!assumeEnd);
  };
})();"#
}
