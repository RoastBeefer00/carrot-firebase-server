// Page behavior that htmx and Alpine don't cover: how a new page is put in
// place, answering a click before the server has, dragging meals between days,
// and telling the server the browser's time zone.
// Everything listens on document, so it keeps working after #page is replaced.
(() => {
  // ---------- time zone ----------

  // The server works out "today" and "this week" from this cookie. The first
  // visit from a browser renders in UTC, so the page reloads once when the
  // cookie is new and the zone would change the date.
  (() => {
    const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
    if (!zone) return;
    const had = document.cookie.split('; ').some((c) => c === `tz=${encodeURIComponent(zone)}`);
    document.cookie = `tz=${encodeURIComponent(zone)}; path=/; max-age=31536000; samesite=lax`;
    const utcDate = new Date().toISOString().slice(0, 10);
    const localDate = new Date().toLocaleDateString('en-CA');
    if (!had && utcDate !== localDate && document.cookie.includes('tz=')) location.reload();
  })();

  // ---------- putting a new page in place ----------

  // Every action answers with the whole page. It is morphed into the one on
  // screen, so what didn't change stays as it is: scroll positions, focus, what
  // was typed, and the state of Alpine components such as an open cooking view.
  // A different recipe has its own key, so it never inherits another's state.
  htmx.defineExtension('alpine-morph', {
    handleSwap(style, target, fragment) {
      if (style !== 'alpine-morph' || !window.Alpine?.morph) return false;
      const to = target.cloneNode(false);
      to.append(...fragment.childNodes);
      Alpine.morph(target, to, {
        key: (el) => el.getAttribute('data-drag') || el.getAttribute('data-key') || el.id || null,
      });
      return Array.from(target.children);
    },
  });

  const page = () => document.getElementById('page');

  // Moving to another page cross-fades briefly. Changes within a page don't:
  // only the recipes that moved, appeared or went away are animated. Where the
  // screen already shows the result (a drop, a tap on a toggle), the answer is
  // put in without a transition, which would only redraw every card.
  document.addEventListener('htmx:beforeTransition', (e) => {
    const config = e.detail.requestConfig;
    const kind = config?.headers?.['X-Optimistic'];
    if (kind && kind !== 'add') {
      e.preventDefault();
      return;
    }
    document.documentElement.dataset.vt = config?.verb === 'get' ? 'page' : 'item';
  });

  // The server never sees the actions it hasn't answered yet, so an answer
  // that is followed by another would undo what the next click already shows.
  // Only the last answer is put on screen.
  let unanswered = 0;
  let resetTimer = null;
  function actedOptimistically() {
    unanswered++;
    clearTimeout(resetTimer);
    // A click that sent nothing must not hold back every later answer.
    resetTimer = setTimeout(() => {
      if (!document.querySelector('.htmx-request')) unanswered = 0;
    }, 10000);
  }
  const optimistic = (config) => !!config?.headers?.['X-Optimistic'];

  document.addEventListener('htmx:configRequest', (e) => {
    const kind = e.detail.elt?.dataset?.optimistic;
    if (kind) e.detail.headers['X-Optimistic'] = kind;
  });
  document.addEventListener('htmx:afterRequest', (e) => {
    if (optimistic(e.detail.requestConfig)) unanswered = Math.max(0, unanswered - 1);
  });

  document.addEventListener('htmx:beforeSwap', (e) => {
    // A session that has ended answers with the login page.
    const answered = new URL(e.detail.xhr.responseURL || location.href);
    if (answered.pathname === '/login' && location.pathname !== '/login') {
      e.detail.shouldSwap = false;
      location.assign('/login');
      return;
    }
    if (e.detail.target?.id !== 'page') return;
    if (drag || (optimistic(e.detail.requestConfig) && unanswered > 1)) {
      e.detail.shouldSwap = false;
      return;
    }
    scrollTopAfterSwap = e.detail.requestConfig?.elt?.hasAttribute?.('data-scroll-top');
  });

  // An action that failed: put the page back as the server has it.
  function failed(e) {
    unanswered = 0;
    if (e.type === 'htmx:sendError') {
      // An ended session answers with a redirect to Google, which a script
      // can't follow. Loading the page the usual way ends at the sign-in.
      if (navigator.onLine) location.reload();
      else toast("You're offline. That didn't save.");
      return;
    }
    toast("That didn't save. Showing what is saved.");
    // A failed refresh is not tried again, or a down server would be asked forever.
    if (!e.detail.pathInfo?.requestPath?.startsWith('/api/view')) refresh();
  }
  document.addEventListener('htmx:responseError', failed);
  document.addEventListener('htmx:sendError', failed);

  function toast(text) {
    const el = document.createElement('div');
    el.className = 'toast';
    el.setAttribute('role', 'status');
    el.textContent = text;
    document.body.append(el);
    el.addEventListener('animationend', () => el.remove());
  }

  // Fetches the page being shown again, without a reload.
  function refresh() {
    htmx.ajax('GET', '/api/view', { source: page(), target: '#page' });
  }

  // ---------- returning to the tab ----------

  // A phone can keep this page open for hours, so what's on screen may be stale
  // and the session may have expired. When the tab comes back, the page is
  // fetched again and morphed in; an expired session lands on the login page.
  // Quick trips to another app are ignored.
  const REFRESH_AFTER_HIDDEN_MS = 30 * 1000;
  let hiddenAt = null;
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      hiddenAt = Date.now();
      return;
    }
    const wasAway = hiddenAt !== null && Date.now() - hiddenAt >= REFRESH_AFTER_HIDDEN_MS;
    hiddenAt = null;
    if (wasAway && !drag && !unanswered) refresh();
  });

  // ---------- re-render helpers ----------

  let scrollTopAfterSwap = false;
  document.addEventListener('htmx:afterSwap', (e) => {
    if (e.detail.target?.id !== 'page') return;
    // The toast is the same element from one answer to the next, so its
    // animation has to be started again.
    document.querySelectorAll('.toast').forEach((el) => {
      el.style.animation = 'none';
      void el.offsetWidth;
      el.style.animation = '';
    });
    // Opening a recipe from the list starts at its top.
    if (scrollTopAfterSwap) window.scrollTo(0, 0);
    scrollTopAfterSwap = false;
  });

  // ---------- answering a click before the server has ----------
  // Buttons marked data-optimistic change on screen at once. The save and the
  // answer follow, and the answer is what stays.

  document.addEventListener('click', (e) => {
    const el = e.target.closest('[data-optimistic]');
    if (!el || el.disabled || el.tagName === 'FORM') return;
    const kind = el.dataset.optimistic;
    actedOptimistically();
    // The recipe this tap is about, if it has a row in the list.
    const row = el.dataset.id ? document.querySelector(`.reader-list [data-drag="${CSS.escape(el.dataset.id)}"]`) : null;
    const article = document.querySelector('.reader-article');
    const open = article && article.dataset.key === el.dataset.id ? article : null;
    if (kind === 'toggle') {
      el.setAttribute('aria-pressed', el.getAttribute('aria-pressed') === 'true' ? 'false' : 'true');
    } else if (kind === 'choice') {
      el.parentElement.querySelectorAll('[aria-pressed]').forEach((chip) => {
        chip.setAttribute('aria-pressed', String(chip === el));
      });
      // The recipe moves to its day in the list at once.
      const zone = document.querySelector(`.reader-list [data-drop="${CSS.escape(el.dataset.day)}"]`);
      if (row && zone) moveInPlace(row, zone);
    } else if (kind === 'remove') {
      row?.classList.add('is-leaving');
      open?.classList.add('is-busy');
    } else if (kind === 'busy') {
      (row ?? open)?.classList.add('is-busy');
    }
  }, true);

  document.addEventListener('submit', (e) => {
    if (e.target.hasAttribute('data-optimistic')) actedOptimistically();
  }, true);

  // Random and picking from a search add recipes the server chooses or finds,
  // so empty rows hold their places at the end of Not planned, where the new ones
  // go, until the answer arrives.
  document.addEventListener('htmx:configRequest', (e) => {
    const el = e.detail.elt;
    if (el?.dataset?.optimistic !== 'add') return;
    let items = document.querySelector('.reader-list [data-drop=""] [data-items]');
    if (!items) {
      // An empty week has no list yet, only a note saying so.
      const note = document.querySelector('.reader-scroll > .empty');
      if (!note) return;
      items = document.createElement('ul');
      items.setAttribute('data-items', '');
      note.replaceWith(items);
    }
    const count = Number(e.detail.parameters?.amount ?? 1) || 1;
    for (let i = 0; i < Math.min(count, 5); i++) {
      const li = document.createElement('li');
      li.setAttribute('aria-hidden', 'true');
      li.innerHTML = '<div class="reader-item is-pending"></div>';
      items.append(li);
    }
    document.querySelector('.reader-list [data-drop=""] [data-empty]')?.classList.add('hidden');
    document.getElementById('typeahead-list')?.replaceChildren();
  });

  // ---------- drag and drop ----------
  // One pointer-based path for mouse and touch, since phones don't fire HTML5
  // drag events. The grip picks a meal up at once. Elsewhere on a meal, a mouse
  // picks it up as soon as it moves and a finger holds for a moment first, so a
  // plain swipe still scrolls. Dropping on a meal on another day swaps their
  // days; dropping anywhere else in a day moves the meal there.
  let drag = null;
  let suppressClick = false;

  function dropTargetAt(x, y) {
    const hit = document.elementFromPoint(x, y);
    if (!hit) return null;
    const meal = hit.closest('[data-drag]');
    if (meal && meal.dataset.drag !== drag.id) {
      const zone = meal.closest('[data-drop]');
      if (zone && zone.dataset.drop !== drag.fromDay) return { el: meal, swap: meal.dataset.drag };
    }
    const zone = hit.closest('[data-drop]');
    return zone ? { el: zone, day: zone.dataset.drop } : null;
  }

  function highlightDrop() {
    const t = dropTargetAt(drag.x, drag.y);
    document.querySelectorAll('.drop, .swap').forEach((el) => {
      if (el !== t?.el) el.classList.remove('drop', 'swap');
    });
    t?.el.classList.add(t.swap ? 'swap' : 'drop');
  }

  function moveGhost() {
    drag.ghost.style.left = `${drag.x - drag.dx}px`;
    drag.ghost.style.top = `${drag.y - drag.dy}px`;
  }

  // Scrolls the page, or the list being dragged in, while the pointer is near
  // its top or bottom edge.
  function autoScroll() {
    if (!drag) return;
    const s = drag.scroller;
    const top = s ? s.getBoundingClientRect().top : 56;
    const bottom = s ? s.getBoundingClientRect().bottom : window.innerHeight;
    const edge = 70;
    let dy = 0;
    if (drag.y < top + edge) dy = -Math.ceil((top + edge - drag.y) / 6);
    else if (drag.y > bottom - edge) dy = Math.ceil((drag.y - (bottom - edge)) / 6);
    if (dy) {
      s ? (s.scrollTop += dy) : window.scrollBy(0, dy);
      highlightDrop();
    }
    requestAnimationFrame(autoScroll);
  }

  function scrollerFor(el) {
    for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
      const o = getComputedStyle(p).overflowY;
      if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) return p;
    }
    return null;
  }

  function startDrag(el, x, y) {
    const rect = el.getBoundingClientRect();
    const ghost = el.cloneNode(true);
    ghost.classList.add('ghost');
    // The copy must not share the tile's transition name.
    ghost.style.viewTransitionName = 'none';
    ghost.style.width = `${rect.width}px`;
    document.body.appendChild(ghost);
    el.classList.add('lifted');
    document.body.classList.add('dragging');
    navigator.vibrate?.(15);
    drag = {
      id: el.dataset.drag,
      fromDay: el.closest('[data-drop]')?.dataset.drop,
      el,
      ghost,
      x,
      y,
      dx: x - rect.left,
      dy: y - rect.top,
      scroller: scrollerFor(el),
    };
    suppressClick = true;
    moveGhost();
    highlightDrop();
    requestAnimationFrame(autoScroll);
  }

  // The page is re-rendered from the server after a drop, but the meal moves
  // right away so the drop doesn't wait on the request.
  function moveInPlace(el, zone) {
    const items = zone.querySelector('[data-items]');
    if (!items) return;
    const from = el.closest('[data-drop]');
    const node = el.closest('li') ?? el;
    items.insertBefore(node, items.querySelector('[data-empty]'));
    zone.querySelector('[data-empty]')?.classList.add('hidden');
    if (from && !from.querySelector('[data-drag]')) from.querySelector('[data-empty]')?.classList.remove('hidden');
  }

  function swapInPlace(a, b) {
    const na = a.closest('li') ?? a;
    const nb = b.closest('li') ?? b;
    const mark = document.createComment('');
    na.replaceWith(mark);
    nb.replaceWith(na);
    mark.replaceWith(nb);
  }

  function send(path, values) {
    actedOptimistically();
    htmx.ajax('POST', path, { source: page(), target: '#page', values, headers: { 'X-Optimistic': 'drag' } });
  }

  function endDrag(commit) {
    if (!drag) return;
    const { id, el, ghost, fromDay } = drag;
    const target = commit ? dropTargetAt(drag.x, drag.y) : null;
    ghost.remove();
    el.classList.remove('lifted');
    document.body.classList.remove('dragging');
    document.querySelectorAll('.drop, .swap').forEach((x) => x.classList.remove('drop', 'swap'));
    drag = null;
    setTimeout(() => {
      suppressClick = false;
    }, 100);
    if (!target) return;
    if (target.swap) {
      swapInPlace(el, target.el);
      send(`/api/plan/swap/${id}`, { with: target.swap });
    } else if (target.day !== fromDay) {
      moveInPlace(el, target.el);
      send(`/api/plan/day/${id}`, { day: target.day });
    }
  }

  document.addEventListener('pointerdown', (e) => {
    const el = e.target.closest('[data-drag]');
    if (!el || drag || e.button !== 0 || e.target.closest('button')) return;
    if (e.target.closest('[data-grip]')) {
      e.preventDefault();
      startDrag(el, e.clientX, e.clientY);
      return;
    }
    const mouse = e.pointerType === 'mouse';
    const sx = e.clientX;
    const sy = e.clientY;
    let lx = sx;
    let ly = sy;
    const timer = mouse ? null : setTimeout(() => {
      cleanup();
      startDrag(el, lx, ly);
    }, 320);
    const move = (ev) => {
      lx = ev.clientX;
      ly = ev.clientY;
      if (Math.hypot(lx - sx, ly - sy) <= (mouse ? 4 : 8)) return;
      clearTimeout(timer);
      cleanup();
      if (mouse) {
        startDrag(el, sx, sy);
        drag.x = lx;
        drag.y = ly;
        moveGhost();
        highlightDrop();
      }
    };
    const stop = () => {
      clearTimeout(timer);
      cleanup();
    };
    function cleanup() {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', stop);
      window.removeEventListener('pointercancel', stop);
    }
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', stop);
    window.addEventListener('pointercancel', stop);
  });

  // A drag ends in a click on the meal, which would open it.
  document.addEventListener('click', (e) => {
    if (suppressClick) {
      e.stopPropagation();
      e.preventDefault();
      suppressClick = false;
    }
  }, true);
  // Links are draggable by default, which would start the browser's own drag.
  document.addEventListener('dragstart', (e) => {
    if (e.target.closest?.('[data-drag]')) e.preventDefault();
  });
  // Stops the long-press menu on touch screens.
  document.addEventListener('contextmenu', (e) => {
    if (e.target.closest('[data-drag]') && e.pointerType !== 'mouse') e.preventDefault();
  });
  // Once a drag starts, the finger moves the meal instead of scrolling the page.
  window.addEventListener('touchmove', (e) => {
    if (drag) e.preventDefault();
  }, { passive: false });
  window.addEventListener('pointermove', (e) => {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    moveGhost();
    highlightDrop();
  });
  window.addEventListener('pointerup', () => endDrag(true));
  window.addEventListener('pointercancel', () => endDrag(false));
})();
