// Client interactions for Tambour public pages: clipboard copy, gallery category filters,
// and browser error reporting to Lookout.
(function () {
  var ERR_URL = 'https://lookout.adam-p-gibbons.workers.dev/err';
  var sent = 0;

  function reportError(payload) {
    if (sent >= 5) return;
    sent += 1;
    try {
      fetch(ERR_URL, {
        method: 'POST',
        mode: 'cors',
        keepalive: true,
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      }).catch(function () {});
    } catch (_) {}
  }

  window.addEventListener('error', function (ev) {
    reportError({
      type: 'error',
      msg: String(ev.message || 'Script error').slice(0, 480),
      path: location.pathname,
      src: ev.filename ? String(ev.filename) : undefined,
      line: typeof ev.lineno === 'number' ? ev.lineno : undefined,
      col: typeof ev.colno === 'number' ? ev.colno : undefined,
      stack: ev.error && ev.error.stack ? String(ev.error.stack).slice(0, 1400) : undefined,
    });
  });

  window.addEventListener('unhandledrejection', function (ev) {
    var reason = ev.reason;
    var msg = reason && reason.message ? reason.message : String(reason || 'Unhandled promise rejection');
    reportError({
      type: 'unhandledrejection',
      msg: String(msg).slice(0, 480),
      path: location.pathname,
      stack: reason && reason.stack ? String(reason.stack).slice(0, 1400) : undefined,
    });
  });

  // Copy buttons for licence keys and CLI snippets.
  document.querySelectorAll('[data-copy]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      var target = document.getElementById(btn.getAttribute('data-copy'));
      if (!target) return;
      var text = 'value' in target ? target.value : target.textContent || '';
      var fallback = function () {
        if (typeof target.focus === 'function' && typeof target.select === 'function') {
          target.focus();
          target.select();
        }
        btn.textContent = 'Selected for copy';
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text.trim()).then(function () {
          var original = btn.getAttribute('data-label') || btn.textContent;
          btn.setAttribute('data-label', original);
          btn.textContent = 'Copied';
          setTimeout(function () {
            btn.textContent = original;
          }, 1800);
        }, fallback);
      } else {
        fallback();
      }
    });
  });

  // Gallery category filter buttons.
  var filterBtns = document.querySelectorAll('[data-filter]');
  var cards = document.querySelectorAll('[data-gallery-card]');
  if (filterBtns.length && cards.length) {
    filterBtns.forEach(function (btn) {
      btn.addEventListener('click', function () {
        var want = btn.getAttribute('data-filter') || 'all';
        filterBtns.forEach(function (b) {
          b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
        });
        cards.forEach(function (card) {
          var cat = card.getAttribute('data-category') || '';
          var isFree = card.getAttribute('data-free') === 'true';
          var show = want === 'all' || (want === 'free' ? isFree : cat === want);
          card.hidden = !show;
        });
      });
    });
  }
})();
