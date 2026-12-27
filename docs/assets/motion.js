/*
 * How things arrive, leave and travel. The values are in one block at the head of hexway.css, under the app's names.
 * Every motion starts from where the thing is now, so a change half way carries on from there. Under reduced motion the fades stay
 * and nothing travels, as in the app.
 */
var Move = (function () {
  var root = document.documentElement,
    reduced = matchMedia('(prefers-reduced-motion: reduce)');
  var known = {};
  reduced.addEventListener('change', function () {
    known = {};
  });
  function value(name) {
    return name in known
      ? known[name]
      : (known[name] = getComputedStyle(root)
          .getPropertyValue('--' + name)
          .trim());
  }
  function time(name) {
    return parseFloat(value(name)) || 0;
  }
  var travels = function () {
    return !reduced.matches;
  };
  function shift(at, by) {
    return by ? 'translate(' + at[0] * by + 'px,' + at[1] * by + 'px)' : 'none';
  }
  /** Where a thing shows now: mid-way through a motion, that is not where it is laid out. */
  function shown(el) {
    var css = getComputedStyle(el);
    return { opacity: css.opacity, transform: css.transform };
  }
  function play(el, frames, timing, done) {
    if (el.moving) {
      el.moving.cancel();
    }
    var a = (el.moving = el.animate(frames, timing));
    a.onfinish = function () {
      if (el.moving === a) {
        el.moving = null;
      }
      if (done) {
        done();
      }
      if (timing.fill) {
        a.cancel();
      }
    };
    return a;
  }

  // ---- A surface: hidden, arriving, there, leaving ----
  function face(el) {
    return el.matches('.pop') ? el : el.querySelector('.pop') || el;
  }
  function up(el) {
    return !el.hidden && !el.classList.contains('leaving');
  }
  /** from: the side it opens from, as [x, y]: [0, 1] is up from a bar at the bottom. */
  function show(el, kind, from) {
    var f = face(el),
      start =
        !el.hidden && f.moving ? shown(f) : up(el) ? null : { opacity: 0, transform: shift(from, time(kind + '-enter-travel')) };
    el.hidden = false;
    el.classList.remove('leaving');
    el.inert = false;
    if (start) {
      play(f, [start, { opacity: 1, transform: 'none' }], {
        duration: time(kind + '-enter'),
        easing: value(kind === 'hover' ? 'linear' : 'decelerate'),
      });
    }
  }
  function hide(el, kind, from, done) {
    if (!up(el)) {
      return;
    }
    var f = face(el);
    el.classList.add('leaving');
    el.inert = true;
    play(
      f,
      [shown(f), { opacity: 0, transform: shift(from, time(kind + '-exit-travel')) }],
      { duration: time(kind + '-exit'), easing: value('accelerate'), fill: 'forwards' },
      function () {
        el.hidden = true;
        el.inert = false;
        el.classList.remove('leaving');
        if (done) {
          done();
        }
      },
    );
  }
  /** The notch grows into its card and folds back into itself; what it holds fades. */
  var FOLDED = 'inset(0px 149px calc(100% - 39px) 149px round 0px 0px 14px 14px)',
    OPEN = 'inset(0px -60px -60px -60px round 0px 0px 0px 0px)';
  function unfold(el, open, done) {
    var f = face(el),
      from = f.moving ? getComputedStyle(f).clipPath : open ? FOLDED : OPEN,
      was = up(el),
      parts = Array.prototype.slice.call(f.children);
    if (open === was) {
      return;
    }
    if (!travels()) {
      (open ? show : hide)(el, 'panel', [0, 0], done);
      return;
    }
    el.hidden = false;
    el.classList.toggle('leaving', !open);
    el.inert = !open;
    play(
      f,
      [{ clipPath: from }, { clipPath: open ? OPEN : FOLDED }],
      {
        duration: time(open ? 'panel-enter' : 'panel-exit'),
        easing: value(open ? 'decelerate' : 'accelerate'),
        fill: open ? undefined : 'forwards',
      },
      open
        ? null
        : function () {
            el.hidden = true;
            el.inert = false;
            el.classList.remove('leaving');
            if (done) {
              done();
            }
          },
    );
    parts.forEach(function (p) {
      play(p, [{ opacity: p.moving ? shown(p).opacity : open ? 0 : 1 }, { opacity: open ? 1 : 0 }], {
        duration: time(open ? 'words-come' : 'words-go'),
        fill: open ? undefined : 'forwards',
      });
    });
  }

  // ---- A row whose parts join, leave or change places ----
  /** Everything that stays glides to its new place, what is new fades in, what is gone fades out where it was. */
  function glide(box, selector, change) {
    var before = {},
      origin = box.getBoundingClientRect(),
      all = function () {
        return Array.prototype.filter.call(box.querySelectorAll(selector), function (el) {
          return !el.classList.contains('gone');
        });
      };
    all().forEach(function (el) {
      before[keyOf(el)] = { el: el, rect: el.getBoundingClientRect() };
    });
    change();
    var now = box.getBoundingClientRect(),
      first = !Object.keys(before).length;
    all().forEach(function (el) {
      var key = keyOf(el),
        was = before[key];
      delete before[key];
      if (first) {
        return;
      }
      if (!was) {
        play(el, [{ opacity: 0 }, { opacity: 1 }], { duration: time('slide') });
        return;
      }
      if (el.moving) {
        el.moving.cancel();
        el.moving = null;
      }
      var r = el.getBoundingClientRect(),
        dx = was.rect.left - r.left,
        dy = was.rect.top - r.top;
      if (travels() && Math.abs(dx) + Math.abs(dy) > 0.5) {
        play(el, [{ transform: 'translate(' + dx + 'px,' + dy + 'px)' }, { transform: 'none' }], {
          duration: time('slide'),
          easing: value('decelerate'),
        });
      }
    });
    Object.keys(before).forEach(function (key) {
      var was = before[key],
        g = was.el.cloneNode(true);
      Array.prototype.slice.call(g.attributes).forEach(function (a) {
        if (/^(data-|id$|aria-)/.test(a.name)) {
          g.removeAttribute(a.name);
        }
      });
      g.classList.add('gone');
      g.inert = true;
      g.setAttribute('aria-hidden', 'true');
      g.style.cssText +=
        ';position:absolute;margin:0;pointer-events:none;left:' +
        (was.rect.left - now.left) +
        'px;top:' +
        (was.rect.top - now.top) +
        'px;width:' +
        was.rect.width +
        'px;height:' +
        was.rect.height +
        'px';
      if (getComputedStyle(box).position === 'static') {
        box.style.position = 'relative';
      }
      box.appendChild(g);
      play(
        g,
        [{ opacity: 1 }, { opacity: 0 }],
        { duration: time('chip-exit'), easing: value('accelerate'), fill: 'forwards' },
        function () {
          g.remove();
        },
      );
    });
    return origin;
  }

  // ---- A redraw that keeps the elements it can, so that a state changes on the element it belongs to ----
  var KEYS = [
    'data-go',
    'data-use',
    'data-hive',
    'data-pick',
    'data-form',
    'data-mod',
    'data-drag',
    'data-file',
    'data-item',
    'data-key',
    'data-tick',
    'data-ask',
    'data-picture',
    'data-lang',
    'data-set-theme',
    'data-do',
  ];
  function keyOf(el) {
    if (el.nodeType !== 1) {
      return '';
    }
    if (el.id) {
      return '#' + el.id;
    }
    for (var i = 0; i < KEYS.length; i += 1) {
      var v = el.getAttribute(KEYS[i]);
      if (v) {
        return KEYS[i] + v;
      }
    }
    return '';
  }
  function alike(a, b) {
    return (
      a.nodeType === b.nodeType &&
      a.nodeName === b.nodeName &&
      (a.nodeType !== 1 ||
        (keyOf(a) === keyOf(b) &&
          (a.getAttribute('class') || '').split(' ')[0] === (b.getAttribute('class') || '').split(' ')[0]))
    );
  }
  function sync(a, b) {
    if (a.nodeType !== 1) {
      if (a.nodeValue !== b.nodeValue) {
        a.nodeValue = b.nodeValue;
      }
      return;
    }
    // A place given by script (the dock's cells) is not in the markup: it stays.
    Array.prototype.slice.call(a.attributes).forEach(function (x) {
      if (x.name !== 'style' && !b.hasAttribute(x.name)) {
        a.removeAttribute(x.name);
      }
    });
    Array.prototype.forEach.call(b.attributes, function (x) {
      if (x.name === 'style' ? a.asked !== x.value && a.getAttribute('style') !== x.value : a.getAttribute(x.name) !== x.value) {
        a.setAttribute(x.name, x.value);
      }
      if (x.name === 'style') {
        a.asked = x.value;
      }
    });
    if (a.type === 'checkbox') {
      a.checked = b.hasAttribute('checked');
    }
    children(a, b);
  }
  function children(a, b) {
    var old = Array.prototype.slice.call(a.childNodes),
      at = a.firstChild;
    Array.prototype.slice.call(b.childNodes).forEach(function (n) {
      var i = old.findIndex(function (o) {
          return o && alike(o, n);
        }),
        o = i < 0 ? n : old[i];
      if (i >= 0) {
        old[i] = null;
        if (!o.isEqualNode(n)) {
          sync(o, n);
        }
      }
      if (o === at) {
        at = at.nextSibling;
      } else {
        a.insertBefore(o, at);
      }
    });
    old.forEach(function (o) {
      if (o && !(o.classList && o.classList.contains('gone'))) {
        o.remove();
      }
    });
  }
  /** always: for a place something else writes in too. */
  function redraw(el, markup, always) {
    if (!always && el.markup === markup && el.firstChild) {
      return;
    }
    el.markup = markup;
    var t = document.createElement('template');
    t.innerHTML = markup;
    children(el, t.content);
  }

  // ---- A change of the whole page: its last picture fades out over the next ----
  /*
    The picture is a copy of what is on screen, beside the body and in its old theme and look. The picture is laid in one frame and the
    page changes in the next, so that neither frame has the work of both. A second change half way lays its copy under the first, so that what shows goes on from there.
  */
  var last = [],
    waiting = null;
  /** The change that waits for its frame, made now. */
  function hurry() {
    var change = waiting;
    waiting = null;
    if (change) {
      change();
    }
  }
  /** Runs once the page has changed: at once when nothing waits. */
  function after(run) {
    var change = waiting;
    if (!change) {
      run();
      return;
    }
    waiting = function () {
      change();
      run();
    };
  }
  /** kind: palette (at once under reduced motion, as in the app), look or form. */
  function fade(change, kind) {
    hurry();
    if (document.hidden || (kind === 'palette' && !travels())) {
      change();
      return;
    }
    var body = document.body,
      veil = document.createElement('div'),
      page = document.createElement('div'),
      holes = [];
    veil.className = 'last-picture';
    veil.dataset.theme = body.dataset.theme;
    veil.inert = true;
    veil.setAttribute('aria-hidden', 'true');
    page.className = body.className;
    page.dataset.look = body.dataset.look;
    // The previews of the looks do not change with the page's look: the copy leaves them open.
    Array.prototype.forEach.call(body.querySelectorAll('.mini'), function (el) {
      var r = el.getBoundingClientRect();
      if (r.width && near(r)) {
        holes.push('M' + r.left + ' ' + r.top + 'h' + r.width + 'v' + r.height + 'h' + -r.width + 'z');
      }
    });
    Array.prototype.forEach.call(
      body.querySelectorAll(
        '.wall, #desk .win, #icons, #dropped .file, #more, :scope > :not(main):not(script):not(svg):not(.wall):not(.skip)',
      ),
      function (el) {
        if (el.hidden || (el.closest('.win') && !el.classList.contains('win'))) {
          return;
        }
        var r = el.getBoundingClientRect(),
          css = getComputedStyle(el),
          copy;
        if (css.visibility === 'hidden' || css.display === 'none' || (r.width && !near(r))) {
          return;
        }
        copy = el.cloneNode(true);
        if (el.closest('main')) {
          copy.style.cssText +=
            ';position:fixed;margin:0;left:' +
            r.left +
            'px;top:' +
            r.top +
            'px;width:' +
            r.width +
            'px;height:' +
            r.height +
            'px' +
            (css.zIndex === 'auto' ? '' : ';z-index:' + css.zIndex);
        }
        page.appendChild(copy);
      },
    );
    veil.appendChild(page);
    if (holes.length) {
      veil.style.clipPath = 'path(evenodd, "M0 0H' + innerWidth + 'V' + innerHeight + 'H0Z' + holes.join('') + '")';
    }
    root.insertBefore(veil, last[0] || null);
    last.unshift(veil);
    if (last.length > 2) {
      last.pop().remove();
    }
    // Glass over glass over glass is what a slow graphics card cannot draw: stacked pictures go without their blur.
    last.forEach(function (v) {
      v.classList.toggle('stacked', last.length > 1);
    });
    // Under the picture the page is at once what it becomes: its parts do not fade a second time.
    waiting = function () {
      body.classList.add('changing');
      change();
      requestAnimationFrame(function () {
        requestAnimationFrame(function () {
          body.classList.remove('changing');
        });
      });
      lift(veil, kind);
    };
    requestAnimationFrame(function () {
      requestAnimationFrame(hurry);
    });
  }
  function lift(veil, kind) {
    play(
      veil,
      [{ opacity: 1 }, { opacity: 0 }],
      {
        duration: time(kind === 'form' ? 'panel-enter' : 'hover-exit'),
        easing: value(kind === 'form' ? 'linear' : 'accelerate'),
        fill: 'forwards',
      },
      function () {
        veil.remove();
        last = last.filter(function (v) {
          return v !== veil;
        });
      },
    );
    if (kind === 'form' && travels()) {
      Array.prototype.forEach.call(document.querySelectorAll('#shell > *, #crown > *'), function (el) {
        play(
          el,
          [
            { transform: 'translateY(' + (el.closest('#crown') ? -1 : 1) * time('panel-enter-travel') + 'px)' },
            { transform: 'none' },
          ],
          { duration: time('panel-enter'), easing: value('decelerate') },
        );
      });
    }
  }

  // ---- A window: toward its button on the bar and back, or from place to place ----
  function rect(el) {
    var r = el && el.getBoundingClientRect();
    return r && r.width ? r : { left: innerWidth / 2, top: innerHeight, width: 48, height: 48 };
  }
  function toward(at, button) {
    var s = Math.max(0.05, button.width / at.width);
    return (
      'translate(' +
      (button.left + button.width / 2 - at.left - at.width / 2) +
      'px,' +
      (button.top + button.height / 2 - at.top - at.height / 2) +
      'px) scale(' +
      s +
      ')'
    );
  }
  function near(r) {
    return r.bottom > -40 && r.top < innerHeight + 40;
  }
  /** The rect of `el` as laid out, with whatever moves it taken off. */
  function laid(el) {
    if (el.moving) {
      el.moving.cancel();
      el.moving = null;
    }
    return el.getBoundingClientRect();
  }
  /** Several at once: every place is read before anything moves, so that the page is laid out once. */
  function sink(windows, buttonOf) {
    windows
      .map(function (w) {
        return { w: w, from: shown(w) };
      })
      .map(function (m) {
        m.at = laid(m.w);
        m.to = near(m.at) && travels() ? toward(m.at, rect(buttonOf(m.w.id))) : 'none';
        return m;
      })
      .filter(function (m) {
        return near(m.at);
      })
      .forEach(function (m) {
        play(
          m.w,
          [
            { opacity: m.from.opacity, transform: m.from.transform, visibility: 'visible' },
            { opacity: 0, transform: m.to, visibility: 'visible' },
          ],
          { duration: time('window'), easing: value('accelerate') },
        );
      });
  }
  /** The same for a window whose title stays in the page: a stand-in keeps the place while it goes. */
  function leave(w, button) {
    var from = shown(w),
      at,
      hold;
    settle(w);
    at = laid(w);
    if (!near(at)) {
      return;
    }
    hold = w.cloneNode(false);
    hold.removeAttribute('id');
    hold.classList.add('min', 'stand-in');
    hold.inert = true;
    hold.appendChild(w.querySelector(':scope > .title').cloneNode(true));
    w.parentNode.insertBefore(hold, w);
    w.hold = hold;
    w.classList.add('going');
    w.style.cssText += ';left:' + at.left + 'px;top:' + at.top + 'px;width:' + at.width + 'px;height:' + at.height + 'px';
    play(
      w,
      [from, { opacity: 0, transform: travels() ? toward(at, rect(button)) : 'none' }],
      { duration: time('window'), easing: value('accelerate'), fill: 'forwards' },
      function () {
        settle(w);
      },
    );
  }
  function settle(w) {
    if (!w.hold) {
      return;
    }
    w.hold.remove();
    w.hold = null;
    w.classList.remove('going');
    ['left', 'top', 'width', 'height'].forEach(function (k) {
      w.style[k] = '';
    });
  }
  function rise(w, button) {
    var from = w.moving && shown(w),
      at;
    settle(w);
    at = laid(w);
    if (!near(at)) {
      return;
    }
    play(
      w,
      [from || { opacity: 0, transform: travels() ? toward(at, rect(button)) : 'none' }, { opacity: 1, transform: 'none' }],
      { duration: time('window'), easing: value('decelerate') },
    );
  }
  /** From where it showed to where it is now laid out; from past the screen, it enters by the nearest edge. */
  function travel(w, from, to) {
    settle(w);
    to = to || laid(w);
    var clamp = function (v, most) {
      return Math.max(-most, Math.min(most, v));
    };
    if (!near(from) && !near(to)) {
      return;
    }
    if (!travels()) {
      play(w, [{ opacity: 0 }, { opacity: 1 }], { duration: time('slide') });
      return;
    }
    play(
      w,
      [
        {
          transform:
            'translate(' + clamp(from.left - to.left, innerWidth) + 'px,' + clamp(from.top - to.top, innerHeight) + 'px)',
        },
        { transform: 'none' },
      ],
      { duration: time('window'), easing: value('decelerate') },
    );
  }
  /** moves: [window, where it showed]. */
  function travelAll(moves) {
    moves
      .map(function (m) {
        settle(m[0]);
        return [m[0], m[1], laid(m[0])];
      })
      .forEach(function (m) {
        travel(m[0], m[1], m[2]);
      });
  }
  /** A thing in the hand flies to `r` and is gone. */
  function fly(el, r, done) {
    var at = el.getBoundingClientRect(),
      end = travels()
        ? 'translate(' +
          (r.left + r.width / 2 - at.left - at.width / 2) +
          'px,' +
          (r.top + r.height / 2 - at.top - at.height / 2) +
          'px)'
        : 'none';
    var base = getComputedStyle(el).transform;
    if (base !== 'none' && end !== 'none') {
      end += ' ' + base;
    } else if (end === 'none') {
      end = base;
    }
    play(
      el,
      [shown(el), { transform: end, opacity: 0 }],
      { duration: time('flight'), easing: value('decelerate'), fill: 'forwards' },
      function () {
        el.remove();
        if (done) {
          done();
        }
      },
    );
  }

  return {
    after: after,
    hurry: hurry,
    time: time,
    value: value,
    travels: travels,
    up: up,
    show: show,
    hide: hide,
    unfold: unfold,
    glide: glide,
    redraw: redraw,
    fade: fade,
    play: play,
    shown: shown,
    sink: sink,
    leave: leave,
    rise: rise,
    travel: travel,
    travelAll: travelAll,
    fly: fly,
  };
})();
