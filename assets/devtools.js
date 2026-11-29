(function () {
  if (window.__nservoDevtools && typeof window.__nservoDevtools.toggle === 'function') {
    window.__nservoDevtools.toggle();
    return;
  }

  var ROOT_ID = 'nservo-devtools-root';
  var HL_ID = 'nservo-devtools-highlight';
  var SPACER_ID = 'nservo-devtools-spacer';
  var SKIP_IDS = {};
  SKIP_IDS[ROOT_ID] = true;
  SKIP_IDS[HL_ID] = true;
  SKIP_IDS[SPACER_ID] = true;
  SKIP_IDS['__nservo_hint_overlay__'] = true;

  // Capture un-hooked fetch so DevTools itself can inspect external script sources
  // without polluting the Network tab.
  var rawFetch = typeof window.fetch === 'function' ? window.fetch.bind(window) : null;

  // Preserve servo-gtk's internal console.log IPC bridge before hooking console.
  var nativeConsole = {};
  ['log', 'info', 'warn', 'error', 'debug'].forEach(function (m) {
    if (window.console && typeof window.console[m] === 'function') {
      nativeConsole[m] = window.console[m].bind(window.console);
    }
  });
  if (!window.__nservoNativeConsoleLog && nativeConsole.log) {
    window.__nservoNativeConsoleLog = nativeConsole.log;
  }
  function postNative(handlerName, value) {
    if (window.__nservoNativeConsoleLog) {
      window.__nservoNativeConsoleLog(
        '__servo_gtk_msg__' + JSON.stringify({ name: handlerName, body: value })
      );
      return true;
    }
    var h = window.servoGtk && window.servoGtk.messageHandlers && window.servoGtk.messageHandlers[handlerName];
    if (h && typeof h.postMessage === 'function') {
      h.postMessage(value);
      return true;
    }
    return false;
  }
  if (window.servoGtk && window.servoGtk.messageHandlers && window.__nservoNativeConsoleLog) {
    Object.keys(window.servoGtk.messageHandlers).forEach(function (name) {
      window.servoGtk.messageHandlers[name] = {
        postMessage: function (value) { postNative(name, value); }
      };
    });
  }

  function el(tag, styles, text) {
    var node = document.createElement(tag);
    if (styles) {
      Object.keys(styles).forEach(function (k) { node.style[k] = styles[k]; });
    }
    if (text !== undefined && text !== null) node.textContent = String(text);
    return node;
  }

  function clearEl(node) {
    while (node.firstChild) node.removeChild(node.firstChild);
  }

  function formatValue(val, depth) {
    depth = depth || 0;
    if (val === null) return 'null';
    if (val === undefined) return 'undefined';
    var t = typeof val;
    if (t === 'string') return depth > 0 ? JSON.stringify(val) : val;
    if (t === 'number' || t === 'boolean' || t === 'symbol' || t === 'bigint') return String(val);
    if (t === 'function') return '[Function' + (val.name ? ': ' + val.name : '') + ']';
    if (val instanceof Error) return (val.name || 'Error') + ': ' + (val.message || '');
    if (val && val.nodeType === 1) {
      var tag = (val.tagName || '').toLowerCase();
      var id = val.id ? '#' + val.id : '';
      var cls = typeof val.className === 'string' && val.className.trim()
        ? '.' + val.className.trim().split(/\s+/).slice(0, 2).join('.')
        : '';
      return '<' + tag + id + cls + '>';
    }
    if (depth >= 2) return Array.isArray(val) ? '[Array(' + val.length + ')]' : '[Object]';
    try {
      if (Array.isArray(val)) {
        var items = val.slice(0, 12).map(function (v) { return formatValue(v, depth + 1); });
        if (val.length > 12) items.push('…(' + val.length + ')');
        return '[' + items.join(', ') + ']';
      }
      var keys = Object.keys(val);
      var pairs = keys.slice(0, 10).map(function (k) {
        return k + ': ' + formatValue(val[k], depth + 1);
      });
      if (keys.length > 10) pairs.push('…');
      return '{ ' + pairs.join(', ') + ' }';
    } catch (_) {
      return String(val);
    }
  }

  // Scrollable pane with a visible, draggable custom vertical scrollbar for Servo.
  function makeScrollPane(bg) {
    var wrap = el('div', {
      position: 'relative', flex: '1', minHeight: '0', minWidth: '0',
      overflow: 'hidden', background: bg || '#16161e', display: 'flex'
    });
    var view = el('div', {
      flex: '1', minHeight: '0', minWidth: '0', overflowY: 'auto', overflowX: 'auto',
      overscrollBehavior: 'contain', paddingRight: '14px', boxSizing: 'border-box'
    });
    var track = el('div', {
      position: 'absolute', top: '3px', right: '3px', bottom: '3px', width: '8px',
      borderRadius: '4px', background: 'rgba(41, 46, 66, 0.7)',
      display: 'none', cursor: 'pointer', zIndex: '5'
    });
    var thumb = el('div', {
      position: 'absolute', left: '0', top: '0', width: '8px', minHeight: '22px',
      borderRadius: '4px', background: 'rgba(122, 162, 247, 0.75)', cursor: 'grab'
    });
    track.appendChild(thumb);
    wrap.appendChild(view);
    wrap.appendChild(track);

    function sync() {
      var sh = view.scrollHeight;
      var ch = view.clientHeight;
      if (sh <= ch + 1 || ch <= 0) {
        track.style.display = 'none';
        return;
      }
      track.style.display = 'block';
      var trackH = Math.max(1, track.clientHeight || (ch - 6));
      var thumbH = Math.max(22, Math.round((ch / sh) * trackH));
      var maxScroll = Math.max(1, sh - ch);
      var maxTop = Math.max(0, trackH - thumbH);
      var top = Math.round((view.scrollTop / maxScroll) * maxTop);
      thumb.style.height = thumbH + 'px';
      thumb.style.top = top + 'px';
    }

    view.addEventListener('scroll', sync, { passive: true });
    view.addEventListener('wheel', function (ev) {
      ev.stopPropagation();
      setTimeout(sync, 0);
    }, { passive: true });
    track.addEventListener('mousedown', function (ev) {
      if (ev.target === thumb) return;
      ev.preventDefault();
      var rect = track.getBoundingClientRect();
      var ratio = Math.max(0, Math.min(1, (ev.clientY - rect.top) / Math.max(1, rect.height)));
      view.scrollTop = ratio * Math.max(0, view.scrollHeight - view.clientHeight);
      sync();
    });
    thumb.addEventListener('mousedown', function (ev) {
      ev.preventDefault();
      ev.stopPropagation();
      var startY = ev.clientY;
      var startScroll = view.scrollTop;
      var maxScroll = Math.max(1, view.scrollHeight - view.clientHeight);
      var trackH = Math.max(1, track.clientHeight - thumb.offsetHeight);
      thumb.style.background = '#bb9af7';
      function onMove(mv) {
        var dy = mv.clientY - startY;
        view.scrollTop = Math.max(0, Math.min(maxScroll, startScroll + (dy / trackH) * maxScroll));
        sync();
      }
      function onUp() {
        thumb.style.background = 'rgba(122, 162, 247, 0.75)';
        window.removeEventListener('mousemove', onMove, true);
        window.removeEventListener('mouseup', onUp, true);
      }
      window.addEventListener('mousemove', onMove, true);
      window.addEventListener('mouseup', onUp, true);
    });

    return { wrap: wrap, view: view, sync: sync };
  }

  function makeBtn(label, title) {
    var b = el('button', {
      background: '#24283b', color: '#c0caf5', border: '1px solid #3b4261',
      borderRadius: '4px', padding: '2px 9px', fontSize: '12px', cursor: 'pointer',
      fontFamily: 'inherit', lineHeight: '1.4'
    }, label);
    b.type = 'button';
    if (title) b.title = title;
    return b;
  }

  // Reserve bottom space on the page while DevTools is visible and force a
  // reflow/redraw so bottom elements remain reachable above DevTools, then
  // notify nservo's GTK4 PageOverlay and scroll tracker.
  var prevHtmlPaddingBottom = document.documentElement
    ? document.documentElement.style.paddingBottom
    : '';
  var prevBodyPaddingBottom = document.body ? document.body.style.paddingBottom : '';
  var prevBodyHeight = document.body ? document.body.style.height : '';
  var prevBodyMaxHeight = document.body ? document.body.style.maxHeight : '';
  var savedBodyOriginals = !!document.body;
  var spacerEl = null;
  var spacerObserver = null;

  function ensureSpacerLast() {
    if (!spacerEl || !document.body) return;
    if (spacerEl.parentNode !== document.body || document.body.lastElementChild !== spacerEl) {
      document.body.appendChild(spacerEl);
    }
  }

  function disconnectSpacerObserver() {
    if (spacerObserver) {
      spacerObserver.disconnect();
      spacerObserver = null;
    }
  }

  function removeSpacer() {
    disconnectSpacerObserver();
    if (spacerEl && spacerEl.parentNode) {
      spacerEl.parentNode.removeChild(spacerEl);
    }
  }

  function refreshPageScroll() {
    if (window.__nservoScroll) {
      if (typeof window.__nservoScroll.refresh === 'function') {
        window.__nservoScroll.refresh();
      } else if (typeof window.__nservoScroll.report === 'function') {
        window.__nservoScroll.report();
      }
    }
  }

  function syncPageClearance(visible) {
    var h = visible ? Math.round(panelHeight) : 0;
    var de = document.documentElement;
    var bd = document.body;
    if (bd && !savedBodyOriginals) {
      prevBodyPaddingBottom = bd.style.paddingBottom;
      prevBodyHeight = bd.style.height;
      prevBodyMaxHeight = bd.style.maxHeight;
      savedBodyOriginals = true;
    }

    if (visible) {
      var htmlOv = '';
      var bodyOv = '';
      var bodyDisplay = '';
      var bodyFlexDir = '';
      try {
        if (de) htmlOv = window.getComputedStyle(de).overflowY || '';
        if (bd) {
          var bcs = window.getComputedStyle(bd);
          bodyOv = bcs.overflowY || '';
          bodyDisplay = bcs.display || '';
          bodyFlexDir = bcs.flexDirection || '';
        }
      } catch (_) {}

      if (bd && htmlOv === 'hidden' && bodyOv === 'hidden') {
        // Full-viewport SPA shell: shrink body height so the app redraws above DevTools.
        removeSpacer();
        bd.style.height = 'calc(100vh - ' + h + 'px)';
        bd.style.maxHeight = 'calc(100vh - ' + h + 'px)';
      } else if (bd && !(bodyDisplay.indexOf('flex') !== -1 && bodyFlexDir.indexOf('row') === 0)) {
        // Standard flow, flex-column, or grid body: append an in-flow bottom spacer
        // so scrolling to the bottom brings all page elements cleanly above DevTools,
        // even when html/body set `height: 100%`.
        bd.style.height = prevBodyHeight;
        bd.style.maxHeight = prevBodyMaxHeight;
        if (!spacerEl) {
          spacerEl = el('div', {
            display: 'block', width: '100%', margin: '0', padding: '0', border: '0',
            pointerEvents: 'none', visibility: 'hidden', flexShrink: '0', clear: 'both',
            boxSizing: 'border-box'
          });
          spacerEl.id = SPACER_ID;
        }
        spacerEl.style.height = h + 'px';
        spacerEl.style.minHeight = h + 'px';
        spacerEl.style.gridColumn = bodyDisplay.indexOf('grid') !== -1 ? '1 / -1' : '';
        ensureSpacerLast();
        if (!spacerObserver && typeof MutationObserver !== 'undefined') {
          spacerObserver = new MutationObserver(ensureSpacerLast);
          spacerObserver.observe(bd, { childList: true });
        }
      } else {
        // Horizontal flex-row body or non-HTML document fallback.
        removeSpacer();
        if (bd) bd.style.paddingBottom = h + 'px';
        else if (de) de.style.paddingBottom = h + 'px';
      }
    } else {
      removeSpacer();
      if (de) de.style.paddingBottom = prevHtmlPaddingBottom;
      if (bd && savedBodyOriginals) {
        bd.style.paddingBottom = prevBodyPaddingBottom;
        bd.style.height = prevBodyHeight;
        bd.style.maxHeight = prevBodyMaxHeight;
      }
    }

    // Force synchronous reflow so the page redraws immediately with the updated height.
    if (de) void de.offsetHeight;
    postNative('nservoDevtools', { op: 'dock', height: h });
    refreshPageScroll();
    if (typeof requestAnimationFrame === 'function') {
      requestAnimationFrame(refreshPageScroll);
    }
    setTimeout(refreshPageScroll, 60);
  }

  // Root docked container (all core styles inline so even strict style-src CSP works).
  var panelHeight = 300;
  var root = el('div', {
    position: 'fixed', left: '0', right: '0', bottom: '0', height: panelHeight + 'px',
    zIndex: '2147483647', background: '#16161e', color: '#c0caf5',
    borderTop: '2px solid #7aa2f7', display: 'flex', flexDirection: 'column',
    fontFamily: '"JetBrains Mono", "Fira Code", monospace', fontSize: '12px',
    lineHeight: '1.45', boxSizing: 'border-box', textAlign: 'left',
    overscrollBehavior: 'contain', boxShadow: '0 -4px 18px rgba(0,0,0,0.55)'
  });
  root.id = ROOT_ID;

  // Vertical resize grip at top of DevTools panel.
  var grip = el('div', {
    height: '5px', cursor: 'ns-resize', background: '#1f2335', flexShrink: '0'
  });
  grip.title = 'Drag to resize DevTools';
  grip.addEventListener('mousedown', function (ev) {
    ev.preventDefault();
    var startY = ev.clientY;
    var startH = panelHeight;
    function onMove(mv) {
      var vh = window.innerHeight || 800;
      panelHeight = Math.max(140, Math.min(vh - 60, startH + (startY - mv.clientY)));
      root.style.height = panelHeight + 'px';
      syncPageClearance(true);
      syncAllScrolls();
    }
    function onUp() {
      window.removeEventListener('mousemove', onMove, true);
      window.removeEventListener('mouseup', onUp, true);
    }
    window.addEventListener('mousemove', onMove, true);
    window.addEventListener('mouseup', onUp, true);
  });

  // Top toolbar.
  var toolbar = el('div', {
    display: 'flex', alignItems: 'center', gap: '6px', padding: '4px 8px',
    background: '#1f2335', borderBottom: '1px solid #292e42', flexShrink: '0'
  });
  var pickBtn = makeBtn('Pick', 'Inspect an element on the page (Esc cancels)');
  var tabBtns = {
    console: makeBtn('Console'),
    elements: makeBtn('Elements'),
    javascript: makeBtn('JavaScript'),
    network: makeBtn('Network'),
    storage: makeBtn('Storage')
  };
  var TAB_ORDER = ['console', 'elements', 'javascript', 'network', 'storage'];
  var spacer = el('div', { flex: '1' });
  var refreshBtn = makeBtn('Refresh');
  var clearBtn = makeBtn('Clear');
  var closeBtn = makeBtn('×', 'Close DevTools (wi / :inspect)');

  toolbar.appendChild(pickBtn);
  TAB_ORDER.forEach(function (k) {
    toolbar.appendChild(tabBtns[k]);
  });
  toolbar.appendChild(spacer);
  toolbar.appendChild(refreshBtn);
  toolbar.appendChild(clearBtn);
  toolbar.appendChild(closeBtn);

  // Highlight overlay for Elements & Picker.
  var highlight = el('div', {
    position: 'fixed', pointerEvents: 'none', zIndex: '2147483646',
    border: '2px solid #7aa2f7', background: 'rgba(122, 162, 247, 0.18)',
    display: 'none', boxSizing: 'border-box'
  });
  highlight.id = HL_ID;
  var hlLabel = el('div', {
    position: 'absolute', left: '0', top: '-20px', background: '#7aa2f7',
    color: '#16161e', fontSize: '11px', fontWeight: 'bold', padding: '1px 6px',
    borderRadius: '3px', whiteSpace: 'nowrap',
    fontFamily: '"JetBrains Mono", monospace'
  });
  highlight.appendChild(hlLabel);

  function showHighlight(target) {
    if (!target || target.nodeType !== 1) {
      highlight.style.display = 'none';
      return;
    }
    var r = target.getBoundingClientRect();
    highlight.style.left = Math.round(r.left) + 'px';
    highlight.style.top = Math.round(r.top) + 'px';
    highlight.style.width = Math.max(2, Math.round(r.width)) + 'px';
    highlight.style.height = Math.max(2, Math.round(r.height)) + 'px';
    highlight.style.display = 'block';
    hlLabel.textContent = formatValue(target) + '  ' + Math.round(r.width) + '×' + Math.round(r.height);
    hlLabel.style.top = r.top < 24 ? '2px' : '-20px';
  }

  function hideHighlight() {
    highlight.style.display = 'none';
  }

  // Body container holding the 4 tabs.
  var bodyArea = el('div', {
    flex: '1', minHeight: '0', display: 'flex', flexDirection: 'column', overflow: 'hidden'
  });

  // --- 1. CONSOLE TAB ---
  var consoleTab = el('div', { flex: '1', minHeight: '0', display: 'flex', flexDirection: 'column' });
  var consolePane = makeScrollPane('#16161e');
  var consoleList = el('div', { padding: '4px 8px' });
  consolePane.view.appendChild(consoleList);

  var replBar = el('div', {
    display: 'flex', alignItems: 'center', gap: '6px', padding: '4px 8px',
    background: '#1a1b26', borderTop: '1px solid #292e42', flexShrink: '0'
  });
  replBar.appendChild(el('span', { color: '#7aa2f7', fontWeight: 'bold' }, '>'));
  var replInput = el('input', {
    flex: '1', background: 'transparent', color: '#c0caf5', border: 'none',
    outline: 'none', fontFamily: 'inherit', fontSize: '12px'
  });
  replInput.type = 'text';
  replInput.placeholder = 'Evaluate JavaScript… (press i for Insert mode, Up/Down history)';
  replBar.appendChild(replInput);
  consoleTab.appendChild(consolePane.wrap);
  consoleTab.appendChild(replBar);

  var LEVEL_COLORS = {
    log: '#c0caf5', info: '#7aa2f7', warn: '#e0af68', error: '#f7768e',
    debug: '#787c99', input: '#bb9af7', result: '#9ece6a'
  };
  var consoleHistory = [];
  var histPos = -1;

  function appendConsole(level, text) {
    var row = el('div', {
      padding: '2px 4px', borderBottom: '1px solid #1f2335',
      whiteSpace: 'pre-wrap', wordBreak: 'break-word',
      color: LEVEL_COLORS[level] || '#c0caf5'
    });
    var tag = el('span', {
      display: 'inline-block', minWidth: '52px', color: '#565f89', fontWeight: 'bold'
    }, '[' + level.toUpperCase() + ']');
    row.appendChild(tag);
    row.appendChild(document.createTextNode(' ' + text));
    consoleList.appendChild(row);
    while (consoleList.childNodes.length > 500) {
      consoleList.removeChild(consoleList.firstChild);
    }
    consolePane.view.scrollTop = consolePane.view.scrollHeight;
    consolePane.sync();
  }

  function runRepl(expr) {
    var code = (expr || '').trim();
    if (!code) return;
    consoleHistory.push(code);
    histPos = consoleHistory.length;
    appendConsole('input', '> ' + code);
    if (!postNative('nservoDevtools', { op: 'eval', code: code })) {
      try {
        var res = (0, eval)(code);
        appendConsole('result', formatValue(res));
      } catch (err) {
        appendConsole('error', formatValue(err));
      }
    }
  }

  replInput.addEventListener('keydown', function (ev) {
    if (ev.key === 'Enter') {
      ev.preventDefault();
      var v = replInput.value;
      replInput.value = '';
      runRepl(v);
    } else if (ev.key === 'ArrowUp') {
      if (consoleHistory.length > 0) {
        ev.preventDefault();
        histPos = Math.max(0, histPos - 1);
        replInput.value = consoleHistory[histPos] || '';
      }
    } else if (ev.key === 'ArrowDown') {
      if (consoleHistory.length > 0) {
        ev.preventDefault();
        histPos = Math.min(consoleHistory.length, histPos + 1);
        replInput.value = consoleHistory[histPos] || '';
      }
    }
  });

  // Hook console.* cleanly while ignoring internal servo-gtk IPC messages.
  ['log', 'info', 'warn', 'error', 'debug'].forEach(function (lvl) {
    if (!window.console) return;
    window.console[lvl] = function () {
      if (lvl === 'log' && arguments.length === 1 && typeof arguments[0] === 'string'
        && arguments[0].indexOf('__servo_gtk_msg__') === 0) {
        if (nativeConsole.log) nativeConsole.log(arguments[0]);
        return;
      }
      var parts = [];
      for (var i = 0; i < arguments.length; i++) parts.push(formatValue(arguments[i]));
      appendConsole(lvl, parts.join(' '));
      if (nativeConsole[lvl]) nativeConsole[lvl].apply(window.console, arguments);
    };
  });
  window.addEventListener('error', function (ev) {
    appendConsole('error', (ev.message || 'Script error') + (ev.lineno ? ' (line ' + ev.lineno + ')' : ''));
  });
  window.addEventListener('unhandledrejection', function (ev) {
    appendConsole('error', 'Unhandled Promise rejection: ' + formatValue(ev.reason));
  });

  // --- 2. ELEMENTS TAB ---
  var elementsTab = el('div', { flex: '1', minHeight: '0', display: 'none', flexDirection: 'row' });
  var treePane = makeScrollPane('#16161e');
  treePane.wrap.style.flex = '1.2';
  treePane.wrap.style.borderRight = '1px solid #292e42';
  var treeList = el('div', { padding: '4px 6px' });
  treePane.view.appendChild(treeList);

  var detailsCol = el('div', { flex: '1', minWidth: '0', display: 'flex', flexDirection: 'column' });
  var detailsPane = makeScrollPane('#1a1b26');
  var detailsBody = el('div', { padding: '6px 8px', whiteSpace: 'pre-wrap', wordBreak: 'break-word' });
  detailsPane.view.appendChild(detailsBody);

  var styleEditBar = el('div', {
    display: 'flex', gap: '4px', padding: '4px 6px',
    background: '#1f2335', borderTop: '1px solid #292e42', flexShrink: '0'
  });
  var styleInput = el('input', {
    flex: '1', background: '#16161e', color: '#9ece6a', border: '1px solid #3b4261',
    borderRadius: '3px', padding: '2px 6px', fontFamily: 'inherit', fontSize: '11px', outline: 'none'
  });
  styleInput.placeholder = 'Set inline CSS on selected (e.g. color: red)';
  var styleApplyBtn = makeBtn('Apply');
  styleEditBar.appendChild(styleInput);
  styleEditBar.appendChild(styleApplyBtn);
  detailsCol.appendChild(detailsPane.wrap);
  detailsCol.appendChild(styleEditBar);

  elementsTab.appendChild(treePane.wrap);
  elementsTab.appendChild(detailsCol);

  var selectedEl = null;
  var treeRowMap = [];

  function isIgnoredNode(node) {
    return !node || node.nodeType !== 1 || SKIP_IDS[node.id] === true;
  }

  function renderDetails(node) {
    clearEl(detailsBody);
    if (!node || node.nodeType !== 1) {
      detailsBody.textContent = 'Click an element on the left (or use Pick) to inspect.';
      detailsPane.sync();
      return;
    }
    var r = node.getBoundingClientRect();
    var cs = null;
    try { cs = window.getComputedStyle(node); } catch (_) {}

    function addSection(title, lines) {
      detailsBody.appendChild(el('div', {
        color: '#bb9af7', fontWeight: 'bold', marginTop: '6px', marginBottom: '2px'
      }, title));
      lines.forEach(function (line) {
        detailsBody.appendChild(el('div', { color: '#c0caf5', paddingLeft: '8px' }, line));
      });
    }

    var attrs = [];
    if (node.attributes) {
      for (var i = 0; i < node.attributes.length; i++) {
        var a = node.attributes[i];
        attrs.push(a.name + '="' + a.value + '"');
      }
    }
    addSection(formatValue(node), attrs.length ? attrs : ['(no attributes)']);
    addSection('Box Model', [
      'rect: ' + Math.round(r.left) + ', ' + Math.round(r.top) + '  (' + Math.round(r.width) + ' × ' + Math.round(r.height) + ')',
      cs ? 'margin: ' + cs.margin : '',
      cs ? 'padding: ' + cs.padding : '',
      cs ? 'border: ' + cs.borderTopWidth + ' ' + cs.borderRightWidth + ' ' + cs.borderBottomWidth + ' ' + cs.borderLeftWidth : ''
    ].filter(Boolean));

    if (cs) {
      var props = [
        'display', 'position', 'z-index', 'overflow', 'color', 'background-color',
        'font-family', 'font-size', 'font-weight', 'line-height', 'flex-direction', 'opacity'
      ];
      addSection('Computed Styles', props.map(function (p) {
        return p + ': ' + cs.getPropertyValue(p);
      }));
    }
    var txt = (node.textContent || '').replace(/\s+/g, ' ').trim();
    if (txt) addSection('Text Preview', [txt.slice(0, 200)]);
    detailsPane.sync();
  }

  function selectElement(node, scrollTree) {
    selectedEl = node;
    showHighlight(node);
    renderDetails(node);
    for (var i = 0; i < treeRowMap.length; i++) {
      var item = treeRowMap[i];
      var match = item.node === node;
      item.row.style.background = match ? '#292e42' : 'transparent';
      item.row.style.color = match ? '#7aa2f7' : '#c0caf5';
      if (match && scrollTree) {
        treePane.view.scrollTop = Math.max(0, item.row.offsetTop - 40);
        treePane.sync();
      }
    }
  }

  function buildDomTree() {
    clearEl(treeList);
    treeRowMap = [];
    var count = 0;
    var MAX_NODES = 1200;

    function walk(node, depth) {
      if (count >= MAX_NODES || isIgnoredNode(node)) return;
      count++;
      var row = el('div', {
        padding: '1px 4px', paddingLeft: (depth * 12 + 4) + 'px', cursor: 'pointer',
        whiteSpace: 'nowrap', borderRadius: '3px'
      });
      var tag = (node.tagName || '').toLowerCase();
      row.appendChild(el('span', { color: '#7aa2f7' }, '<' + tag));
      if (node.id) row.appendChild(el('span', { color: '#e0af68' }, '#' + node.id));
      if (typeof node.className === 'string' && node.className.trim()) {
        row.appendChild(el('span', { color: '#9ece6a' }, '.' + node.className.trim().split(/\s+/).slice(0, 2).join('.')));
      }
      row.appendChild(el('span', { color: '#7aa2f7' }, '>'));
      row.addEventListener('click', function () { selectElement(node, false); });
      row.addEventListener('mouseenter', function () { showHighlight(node); });
      row.addEventListener('mouseleave', function () {
        if (selectedEl) showHighlight(selectedEl); else hideHighlight();
      });
      treeList.appendChild(row);
      treeRowMap.push({ node: node, row: row });

      var children = node.children || [];
      for (var i = 0; i < children.length && count < MAX_NODES; i++) {
        walk(children[i], depth + 1);
      }
    }

    if (document.documentElement) walk(document.documentElement, 0);
    if (count >= MAX_NODES) {
      treeList.appendChild(el('div', { color: '#787c99', padding: '4px' }, '… truncated at ' + MAX_NODES + ' elements'));
    }
    if (selectedEl) selectElement(selectedEl, false);
    else renderDetails(null);
    treePane.sync();
  }

  function applyInlineCss() {
    if (!selectedEl || !styleInput.value.trim()) return;
    var parts = styleInput.value.split(':');
    if (parts.length < 2) return;
    var prop = parts[0].trim();
    var val = parts.slice(1).join(':').trim().replace(/;$/, '');
    try {
      selectedEl.style.setProperty(prop, val);
      styleInput.value = '';
      renderDetails(selectedEl);
      showHighlight(selectedEl);
    } catch (_) {}
  }
  styleApplyBtn.addEventListener('click', applyInlineCss);
  styleInput.addEventListener('keydown', function (ev) {
    if (ev.key === 'Enter') { ev.preventDefault(); applyInlineCss(); }
  });

  // --- 3. JAVASCRIPT TAB ---
  var javascriptTab = el('div', { flex: '1', minHeight: '0', display: 'none', flexDirection: 'row' });
  var jsListPane = makeScrollPane('#16161e');
  jsListPane.wrap.style.flex = '0.95';
  jsListPane.wrap.style.borderRight = '1px solid #292e42';
  var jsList = el('div', { padding: '4px 6px' });
  jsListPane.view.appendChild(jsList);

  var jsCodePane = makeScrollPane('#1a1b26');
  jsCodePane.wrap.style.flex = '1.35';
  var jsCodeBody = el('div', { padding: '6px 8px', whiteSpace: 'pre-wrap', wordBreak: 'break-word' });
  jsCodePane.view.appendChild(jsCodeBody);

  javascriptTab.appendChild(jsListPane.wrap);
  javascriptTab.appendChild(jsCodePane.wrap);

  var jsRowMap = [];
  var jsSourceCache = {};

  function formatBytes(len) {
    if (len < 1024) return len + ' B';
    return (len / 1024).toFixed(1) + ' KB';
  }

  function shortScriptName(src, idx) {
    try {
      var u = new URL(src, window.location.href);
      var parts = u.pathname.split('/').filter(Boolean);
      var last = parts.length ? parts[parts.length - 1] : u.hostname;
      return last + (u.search ? u.search.slice(0, 24) : '');
    } catch (_) {
      return src.slice(-40) || ('script #' + idx);
    }
  }

  function renderCodeLines(container, source) {
    var MAX_CHARS = 120000;
    var truncated = source.length > MAX_CHARS;
    var text = truncated ? source.slice(0, MAX_CHARS) : source;
    var lines = text.split('\n');
    var MAX_LINES = 1500;
    if (lines.length > MAX_LINES) {
      lines = lines.slice(0, MAX_LINES);
      truncated = true;
    }
    var pre = el('div', {
      marginTop: '6px', background: '#16161e', border: '1px solid #292e42',
      borderRadius: '4px', padding: '4px 6px', fontSize: '11px', lineHeight: '1.4'
    });
    for (var i = 0; i < lines.length; i++) {
      var row = el('div', { display: 'flex', whiteSpace: 'pre', gap: '8px' });
      row.appendChild(el('span', {
        color: '#565f89', minWidth: '34px', textAlign: 'right', userSelect: 'none', flexShrink: '0'
      }, String(i + 1)));
      row.appendChild(el('span', { color: '#c0caf5' }, lines[i]));
      pre.appendChild(row);
    }
    if (truncated) {
      pre.appendChild(el('div', { color: '#787c99', paddingTop: '4px' }, '… source preview truncated'));
    }
    container.appendChild(pre);
  }

  function highlightJsRow(activeRow) {
    for (var i = 0; i < jsRowMap.length; i++) {
      var match = jsRowMap[i] === activeRow;
      jsRowMap[i].style.background = match ? '#292e42' : 'transparent';
    }
  }

  function showScriptDetails(node, rowEl) {
    highlightJsRow(rowEl);
    hideHighlight();
    clearEl(jsCodeBody);

    var src = node.getAttribute('src') || '';
    var type = node.getAttribute('type') || 'text/javascript';
    var parentTag = node.parentElement ? '<' + node.parentElement.tagName.toLowerCase() + '>' : '(detached)';

    jsCodeBody.appendChild(el('div', { color: '#bb9af7', fontWeight: 'bold', marginBottom: '4px' },
      src ? 'External <script>' : 'Inline <script>'));

    var meta = [
      'parent: ' + parentTag,
      'type: ' + type
    ];
    if (src) meta.push('src: ' + (node.src || src));
    if (node.async) meta.push('async: true');
    if (node.defer) meta.push('defer: true');
    if (node.noModule) meta.push('nomodule: true');
    if (node.id) meta.push('id: #' + node.id);
    if (node.crossOrigin) meta.push('crossorigin: ' + node.crossOrigin);
    if (node.integrity) meta.push('integrity: ' + node.integrity);

    meta.forEach(function (line) {
      jsCodeBody.appendChild(el('div', { color: '#9aa5ce', paddingLeft: '6px' }, line));
    });

    if (!src) {
      var code = node.textContent || '';
      jsCodeBody.appendChild(el('div', { color: '#7aa2f7', fontWeight: 'bold', marginTop: '8px' },
        'Source (' + formatBytes(code.length) + ')'));
      if (code.trim()) {
        renderCodeLines(jsCodeBody, code);
      } else {
        jsCodeBody.appendChild(el('div', { color: '#787c99', paddingLeft: '6px' }, '(empty script)'));
      }
      jsCodePane.view.scrollTop = 0;
      jsCodePane.sync();
      return;
    }

    var fullUrl = node.src || src;
    var statusLine = el('div', { color: '#7aa2f7', fontWeight: 'bold', marginTop: '8px' }, 'Source');
    jsCodeBody.appendChild(statusLine);

    if (Object.prototype.hasOwnProperty.call(jsSourceCache, fullUrl)) {
      var cached = jsSourceCache[fullUrl];
      if (cached.ok) {
        statusLine.textContent = 'Source (' + formatBytes(cached.text.length) + ')';
        renderCodeLines(jsCodeBody, cached.text);
      } else {
        jsCodeBody.appendChild(el('div', { color: '#e0af68', paddingLeft: '6px' }, cached.err));
      }
      jsCodePane.view.scrollTop = 0;
      jsCodePane.sync();
      return;
    }

    var loadingMsg = el('div', { color: '#787c99', paddingLeft: '6px' }, 'Loading script source…');
    jsCodeBody.appendChild(loadingMsg);
    jsCodePane.view.scrollTop = 0;
    jsCodePane.sync();

    if (!rawFetch) {
      loadingMsg.textContent = '(fetch unavailable to load external script source)';
      return;
    }
    rawFetch(fullUrl).then(function (resp) {
      if (!resp.ok) throw new Error('HTTP ' + resp.status);
      return resp.text();
    }).then(function (text) {
      jsSourceCache[fullUrl] = { ok: true, text: text };
      if (loadingMsg.parentNode) loadingMsg.parentNode.removeChild(loadingMsg);
      statusLine.textContent = 'Source (' + formatBytes(text.length) + ')';
      renderCodeLines(jsCodeBody, text);
      jsCodePane.sync();
    }, function (err) {
      var msg = 'Cannot read cross-origin or blocked script source (' + formatValue(err) + ')';
      jsSourceCache[fullUrl] = { ok: false, err: msg };
      if (loadingMsg.parentNode) {
        loadingMsg.style.color = '#e0af68';
        loadingMsg.textContent = msg;
      }
      jsCodePane.sync();
    });
  }

  function showInlineHandlerDetails(node, attrName, attrVal, rowEl) {
    highlightJsRow(rowEl);
    showHighlight(node);
    clearEl(jsCodeBody);
    jsCodeBody.appendChild(el('div', { color: '#bb9af7', fontWeight: 'bold', marginBottom: '4px' },
      'Inline Event Handler: ' + attrName));
    jsCodeBody.appendChild(el('div', { color: '#9aa5ce', paddingLeft: '6px' }, 'element: ' + formatValue(node)));
    jsCodeBody.appendChild(el('div', { color: '#7aa2f7', fontWeight: 'bold', marginTop: '8px' }, 'Handler Code'));
    renderCodeLines(jsCodeBody, attrVal);
    jsCodePane.view.scrollTop = 0;
    jsCodePane.sync();
  }

  function renderScripts() {
    clearEl(jsList);
    jsRowMap = [];
    var scripts = [];
    var nodes = document.querySelectorAll('script');
    for (var i = 0; i < nodes.length; i++) {
      if (!isIgnoredNode(nodes[i])) scripts.push(nodes[i]);
    }

    var extCount = 0;
    var inlineCount = 0;
    scripts.forEach(function (s) {
      if (s.getAttribute('src')) extCount++; else inlineCount++;
    });

    jsList.appendChild(el('div', {
      color: '#bb9af7', fontWeight: 'bold', padding: '2px 4px', borderBottom: '1px solid #292e42'
    }, scripts.length + ' <script> elements (' + extCount + ' external, ' + inlineCount + ' inline)'));

    if (!scripts.length) {
      jsList.appendChild(el('div', { color: '#787c99', padding: '4px' }, '(no <script> elements on page)'));
    }

    var firstRow = null;
    var firstNode = null;
    var inlineIdx = 0;
    scripts.forEach(function (s, idx) {
      var src = s.getAttribute('src') || '';
      var type = s.getAttribute('type') || '';
      var isExt = !!src;
      if (!isExt) inlineIdx++;

      var row = el('div', {
        display: 'flex', alignItems: 'center', gap: '6px', padding: '2px 4px',
        cursor: 'pointer', whiteSpace: 'nowrap', borderRadius: '3px', borderBottom: '1px solid #1f2335'
      });
      row.title = isExt ? (s.src || src) : ('Inline script #' + inlineIdx);
      row.appendChild(el('span', {
        color: isExt ? '#7aa2f7' : '#e0af68', fontWeight: 'bold', minWidth: '52px', fontSize: '11px'
      }, isExt ? '[EXT]' : '[INLINE]'));

      var label = isExt
        ? shortScriptName(src, idx + 1)
        : ('inline #' + inlineIdx + ' (' + formatBytes((s.textContent || '').length) + ')');
      row.appendChild(el('span', { color: '#c0caf5' }, label));

      var flags = [];
      if (type && type !== 'text/javascript' && type !== 'application/javascript') flags.push(type);
      if (s.async) flags.push('async');
      if (s.defer) flags.push('defer');
      if (flags.length) {
        row.appendChild(el('span', { color: '#787c99', fontSize: '11px' }, '[' + flags.join(', ') + ']'));
      }

      row.addEventListener('click', function () { showScriptDetails(s, row); });
      jsList.appendChild(row);
      jsRowMap.push(row);
      if (!firstRow) { firstRow = row; firstNode = s; }
    });

    // Also list elements with inline JavaScript `on*` event handler attributes.
    var handlers = [];
    var allEls = document.querySelectorAll('*');
    for (var j = 0; j < allEls.length && handlers.length < 200; j++) {
      var elNode = allEls[j];
      if (isIgnoredNode(elNode) || (root && root.contains(elNode))) continue;
      var attrs = elNode.attributes;
      if (!attrs) continue;
      for (var k = 0; k < attrs.length && handlers.length < 200; k++) {
        var an = attrs[k].name;
        if (an.length > 2 && an.slice(0, 2).toLowerCase() === 'on') {
          handlers.push({ node: elNode, name: an, value: attrs[k].value || '' });
        }
      }
    }
    if (handlers.length) {
      jsList.appendChild(el('div', {
        color: '#bb9af7', fontWeight: 'bold', padding: '6px 4px 2px', borderBottom: '1px solid #292e42'
      }, handlers.length + ' inline event handlers (on*)'));
      handlers.forEach(function (h) {
        var row = el('div', {
          display: 'flex', alignItems: 'center', gap: '6px', padding: '2px 4px',
          cursor: 'pointer', whiteSpace: 'nowrap', borderRadius: '3px', borderBottom: '1px solid #1f2335'
        });
        row.appendChild(el('span', { color: '#9ece6a', fontWeight: 'bold', minWidth: '52px', fontSize: '11px' }, h.name));
        row.appendChild(el('span', { color: '#c0caf5' }, formatValue(h.node)));
        row.addEventListener('click', function () { showInlineHandlerDetails(h.node, h.name, h.value, row); });
        jsList.appendChild(row);
        jsRowMap.push(row);
      });
    }

    if (firstRow && firstNode) {
      showScriptDetails(firstNode, firstRow);
    } else {
      clearEl(jsCodeBody);
      jsCodeBody.textContent = 'Select a <script> element on the left to inspect its attributes and source code.';
      jsCodePane.sync();
    }
    jsListPane.sync();
  }

  // --- 4. NETWORK TAB ---
  var networkTab = el('div', { flex: '1', minHeight: '0', display: 'none', flexDirection: 'column' });
  var netPane = makeScrollPane('#16161e');
  var netList = el('div', { padding: '4px 8px' });
  netPane.view.appendChild(netList);
  networkTab.appendChild(netPane.wrap);

  function addNetEntry(kind, method, url, status, ms) {
    var row = el('div', {
      display: 'flex', gap: '8px', padding: '2px 4px',
      borderBottom: '1px solid #1f2335', whiteSpace: 'nowrap'
    });
    var stColor = status >= 400 || status === 'ERR' ? '#f7768e' : '#9ece6a';
    row.appendChild(el('span', { color: '#bb9af7', minWidth: '40px' }, kind));
    row.appendChild(el('span', { color: '#7aa2f7', minWidth: '42px', fontWeight: 'bold' }, method));
    row.appendChild(el('span', { color: stColor, minWidth: '36px' }, String(status)));
    row.appendChild(el('span', { color: '#787c99', minWidth: '54px' }, ms + 'ms'));
    row.appendChild(el('span', { color: '#c0caf5' }, String(url)));
    netList.appendChild(row);
    while (netList.childNodes.length > 300) netList.removeChild(netList.firstChild);
    netPane.sync();
  }

  if (rawFetch) {
    window.fetch = function (input, init) {
      var method = (init && init.method) || (input && input.method) || 'GET';
      var url = typeof input === 'string' ? input : (input && input.url) || String(input);
      var t0 = Date.now();
      return rawFetch.apply(window, arguments).then(function (resp) {
        addNetEntry('fetch', method.toUpperCase(), url, resp.status, Date.now() - t0);
        return resp;
      }, function (err) {
        addNetEntry('fetch', method.toUpperCase(), url, 'ERR', Date.now() - t0);
        throw err;
      });
    };
  }
  if (window.XMLHttpRequest && XMLHttpRequest.prototype) {
    var origOpen = XMLHttpRequest.prototype.open;
    var origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (method, url) {
      this.__nservoMethod = (method || 'GET').toUpperCase();
      this.__nservoUrl = String(url || '');
      return origOpen.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function () {
      var xhr = this;
      var t0 = Date.now();
      xhr.addEventListener('loadend', function () {
        addNetEntry('xhr', xhr.__nservoMethod || 'GET', xhr.__nservoUrl || '', xhr.status || 'ERR', Date.now() - t0);
      });
      return origSend.apply(this, arguments);
    };
  }

  // --- 4. STORAGE TAB ---
  var storageTab = el('div', { flex: '1', minHeight: '0', display: 'none', flexDirection: 'column' });
  var storagePane = makeScrollPane('#16161e');
  var storageList = el('div', { padding: '6px 8px', whiteSpace: 'pre-wrap', wordBreak: 'break-word' });
  storagePane.view.appendChild(storageList);
  storageTab.appendChild(storagePane.wrap);

  function renderStorage() {
    clearEl(storageList);
    function addGroup(title, pairs) {
      storageList.appendChild(el('div', {
        color: '#bb9af7', fontWeight: 'bold', marginTop: '6px', marginBottom: '2px'
      }, title));
      if (!pairs.length) {
        storageList.appendChild(el('div', { color: '#787c99', paddingLeft: '8px' }, '(empty)'));
        return;
      }
      pairs.forEach(function (p) {
        storageList.appendChild(el('div', { paddingLeft: '8px', color: '#c0caf5' }, p));
      });
    }
    var cookies = [];
    try {
      if (document.cookie) {
        cookies = document.cookie.split(';').map(function (c) { return c.trim(); }).filter(Boolean);
      }
    } catch (_) { cookies = ['(unavailable on this origin)']; }
    addGroup('Cookies', cookies);

    [['localStorage', 'localStorage'], ['sessionStorage', 'sessionStorage']].forEach(function (pair) {
      var rows = [];
      try {
        var st = window[pair[1]];
        if (st) {
          for (var i = 0; i < st.length; i++) {
            var k = st.key(i);
            rows.push(k + ' = ' + st.getItem(k));
          }
        }
      } catch (_) { rows = ['(unavailable on this origin)']; }
      addGroup(pair[0], rows);
    });
    storagePane.sync();
  }

  // --- ELEMENT PICKER ---
  var picking = false;
  function stopPicking() {
    if (!picking) return;
    picking = false;
    pickBtn.style.background = '#24283b';
    pickBtn.style.color = '#c0caf5';
    window.removeEventListener('mousemove', onPickMove, true);
    window.removeEventListener('click', onPickClick, true);
    window.removeEventListener('keydown', onPickKey, true);
    if (!selectedEl) hideHighlight();
  }
  function pickTargetAt(ev) {
    var target = document.elementFromPoint(ev.clientX, ev.clientY);
    if (!target || (target.closest && target.closest('#' + ROOT_ID + ', #' + HL_ID))) return null;
    return target;
  }
  function onPickMove(ev) {
    var t = pickTargetAt(ev);
    if (t) showHighlight(t);
  }
  function onPickClick(ev) {
    var t = pickTargetAt(ev);
    if (!t) return;
    ev.preventDefault();
    ev.stopPropagation();
    stopPicking();
    showTab('elements');
    buildDomTree();
    selectElement(t, true);
  }
  function onPickKey(ev) {
    if (ev.key === 'Escape') {
      ev.preventDefault();
      stopPicking();
    }
  }
  pickBtn.addEventListener('click', function () {
    if (picking) { stopPicking(); return; }
    picking = true;
    pickBtn.style.background = '#7aa2f7';
    pickBtn.style.color = '#16161e';
    window.addEventListener('mousemove', onPickMove, true);
    window.addEventListener('click', onPickClick, true);
    window.addEventListener('keydown', onPickKey, true);
  });

  // --- TAB SWITCHING & MOUNT ---
  var activeTab = 'console';
  var tabPanels = {
    console: consoleTab, elements: elementsTab, javascript: javascriptTab,
    network: networkTab, storage: storageTab
  };

  function syncAllScrolls() {
    consolePane.sync();
    treePane.sync();
    detailsPane.sync();
    jsListPane.sync();
    jsCodePane.sync();
    netPane.sync();
    storagePane.sync();
  }

  function showTab(name) {
    activeTab = name;
    Object.keys(tabPanels).forEach(function (k) {
      tabPanels[k].style.display = k === name ? 'flex' : 'none';
      tabBtns[k].style.background = k === name ? '#3b4261' : '#24283b';
      tabBtns[k].style.color = k === name ? '#7aa2f7' : '#c0caf5';
      tabBtns[k].style.fontWeight = k === name ? 'bold' : 'normal';
    });
    if (name === 'elements') buildDomTree();
    if (name === 'javascript') renderScripts();
    if (name === 'storage') renderStorage();
    setTimeout(syncAllScrolls, 0);
  }

  TAB_ORDER.forEach(function (k) {
    tabBtns[k].addEventListener('click', function () { showTab(k); });
  });
  refreshBtn.addEventListener('click', function () {
    if (activeTab === 'elements') buildDomTree();
    else if (activeTab === 'javascript') renderScripts();
    else if (activeTab === 'storage') renderStorage();
    syncAllScrolls();
  });
  clearBtn.addEventListener('click', function () {
    if (activeTab === 'console') { clearEl(consoleList); consolePane.sync(); }
    else if (activeTab === 'network') { clearEl(netList); netPane.sync(); }
  });
  closeBtn.addEventListener('click', function () {
    stopPicking();
    hideHighlight();
    root.style.display = 'none';
    syncPageClearance(false);
  });

  bodyArea.appendChild(consoleTab);
  bodyArea.appendChild(elementsTab);
  bodyArea.appendChild(javascriptTab);
  bodyArea.appendChild(networkTab);
  bodyArea.appendChild(storageTab);
  root.appendChild(grip);
  root.appendChild(toolbar);
  root.appendChild(bodyArea);

  var host = document.documentElement || document.body;
  if (host) {
    host.appendChild(highlight);
    host.appendChild(root);
  }
  syncPageClearance(true);
  showTab('console');
  appendConsole('info', 'nservo DevTools ready (CSP & Trusted-Types safe). Press i to type in Console.');

  var allScrollPanes = [consolePane, treePane, detailsPane, jsListPane, jsCodePane, netPane, storagePane];
  var primaryPaneByTab = {
    console: consolePane, elements: treePane, javascript: jsListPane,
    network: netPane, storage: storagePane
  };

  window.__nservoDevtools = {
    toggle: function () {
      var hidden = root.style.display === 'none';
      root.style.display = hidden ? 'flex' : 'none';
      syncPageClearance(hidden);
      if (!hidden) {
        stopPicking();
        hideHighlight();
      } else {
        setTimeout(syncAllScrolls, 0);
      }
    },
    scrollAt: function (x, y, dx, dy) {
      if (root.style.display === 'none') return;
      var hit = document.elementFromPoint(x, y);
      var target = null;
      if (hit) {
        for (var i = 0; i < allScrollPanes.length; i++) {
          if (allScrollPanes[i].wrap.contains(hit)) {
            target = allScrollPanes[i];
            break;
          }
        }
      }
      if (!target) target = primaryPaneByTab[activeTab] || consolePane;
      target.view.scrollTop += dy;
      target.view.scrollLeft += dx;
      target.sync();
    },
    onEvalResult: function (ok, text) {
      appendConsole(ok ? 'result' : 'error', text);
    },
    formatValue: formatValue
  };
})();
