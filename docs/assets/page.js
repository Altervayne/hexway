/*
 * The shell the page is driven from: bar or dock, Start, hives, a routine, the shelf, the quick ring. Drawings: hexway.js. What the
 * page lists: parts.js. The modules: tools.js.
 * Nothing is stored: a reload is a fresh page, and "Put this page back" does the same without one.
 */
var P = (function () {
  var T = HX.T,
    body = document.body,
    SECTIONS = Parts.SECTIONS,
    MODULES = Parts.MODULES,
    STEPS = Parts.STEPS,
    PICTURES = Parts.PICTURES,
    word = Parts.word,
    section = Parts.section,
    title = Parts.title,
    prefs = Parts.prefs,
    stepWords = Parts.stepWords,
    g = Parts.glyph,
    $ = function (id) {
      return document.getElementById(id);
    };
  var FRESH = {
    look: 'premium',
    docked: false,
    old: false,
    here: 'hexway',
    pop: '',
    added: {},
    hives: [],
    staged: null,
    shelf: [],
    out: [],
    trusted: false,
    ticks: { looks: true, ring: true },
    picture: 0,
  };
  var view = JSON.parse(JSON.stringify(FRESH)),
    drag = null,
    run = null;
  var still = function () {
      return matchMedia('(prefers-reduced-motion: reduce)').matches;
    },
    phone = function () {
      return matchMedia('(max-width: 760px)').matches;
    };
  function safe(text) {
    var d = document.createElement('div');
    d.textContent = text;
    return d.innerHTML.replace(/"/g, '&quot;');
  }

  function hiveOf(id) {
    return view.hives.find(function (h) {
      return h.members.indexOf(id) >= 0;
    });
  }
  function hive(id) {
    return view.hives.find(function (h) {
      return h.id === +id;
    });
  }
  function light(tint) {
    return 'color-mix(in srgb, ' + tint + ' 55%, var(--bar-ink))';
  }

  // ---- The bar and the dock ----
  function apps(size) {
    return SECTIONS.map(function (s) {
      var h = hiveOf(s.id),
        here = s.id === view.here,
        name = word(s.name);
      return {
        icon: s.icon(size),
        marks: 1,
        here: here,
        tab: h && light(h.tint),
        tip: name,
        attrs:
          'type="button" data-go="' +
          s.id +
          '" data-drag="win:' +
          s.id +
          '" title="' +
          (view.docked ? '' : name) +
          '" aria-label="' +
          name +
          (h ? ', ' + safe(h.name) : '') +
          '"' +
          (here ? ' aria-current="true"' : ''),
      };
    }).concat(
      MODULES.filter(function (m) {
        return view.added[m.id];
      }).map(function (m) {
        return {
          icon:
            '<span class="box" style="width:' +
            size +
            'px;height:' +
            size +
            'px"><span class="ico neutral mine">' +
            Art.moduleLogo(m.id, 48) +
            '</span></span>',
          tip: m.name,
          attrs:
            'type="button" data-use="' +
            m.id +
            '" title="' +
            (view.docked ? '' : m.name) +
            '" aria-label="' +
            T('Open ', 'Ouvrir ') +
            m.name +
            '"',
        };
      }),
    );
  }
  function monogram(h) {
    return (
      '<span class="cellhex" style="--tint:' +
      h.tint +
      '">' +
      HX.inked(safe(h.name.trim().charAt(0).toUpperCase() || 'H'), 26, 24, 11) +
      '</span>'
    );
  }
  function hiveAttrs(h) {
    var on = view.staged && view.staged.hive === h.id;
    return (
      'type="button" data-hive="' +
      h.id +
      '" aria-pressed="' +
      !!on +
      '" aria-label="' +
      T('Hive ', 'Ruche ') +
      safe(h.name) +
      ', ' +
      h.members.length +
      T(' windows', ' fen\u00eatres') +
      '" title="' +
      T('Right-click to edit', 'Clic droit pour modifier') +
      '"'
    );
  }
  function plate(h) {
    return (
      '<button class="hive' +
      (view.staged && view.staged.hive === h.id ? ' here' : '') +
      '" style="--tint:' +
      h.tint +
      '" ' +
      hiveAttrs(h) +
      '>' +
      monogram(h) +
      (innerWidth > 1180 ? '<span class="cut">' + safe(h.name) + '</span>' : '') +
      '<span class="run">' +
      '<i></i>'.repeat(h.members.length) +
      '</span></button>'
    );
  }
  var startAttrs = function () {
    return (
      'type="button" data-do="start" id="start-button" aria-expanded="' +
      (view.pop === 'panel') +
      '" aria-label="' +
      T('Start: contents of this page', 'D\u00e9marrer : sommaire de cette page') +
      '"'
    );
  };
  var statusAttrs = function (id) {
    return (
      'type="button" data-do="quick" ' +
      (id ? 'id="' + id + '" ' : '') +
      'aria-label="' +
      T('Page settings: theme, language, look', 'R\u00e9glages de la page : th\u00e8me, langue, style') +
      '"'
    );
  };
  function dots() {
    return (
      '<svg width="22" height="22" viewBox="0 0 22 22" fill="currentColor">' +
      [4, 11, 18]
        .map(function (x) {
          return [4, 11, 18]
            .map(function (y) {
              return '<circle cx="' + x + '" cy="' + y + '" r="2.100"/>';
            })
            .join('');
        })
        .join('') +
      '</svg>'
    );
  }
  function drawShell() {
    if (drag && drag.on) {
      return;
    }
    var held = keyOf(document.activeElement, '#shell,#crown');
    body.dataset.look = view.look;
    body.classList.toggle('docked', view.docked && !view.old);
    // Buttons that join, leave or change places glide; between two forms, and at another width, they are simply there.
    var row = rowOf(),
      parts = view.hives
        .map(function (h) {
          return 'h' + h.id;
        })
        .concat(Object.keys(view.added))
        .join(),
      plate = row && row.querySelector('.body'),
      was = plate && plate.getBoundingClientRect();
    if (row && row.parts !== parts && row.wide === innerWidth) {
      Move.glide(row, '[data-seat], .task, .hive', paint);
      if (was && Move.travels()) {
        var to = plate.getBoundingClientRect(),
          box = row.getBoundingClientRect();
        Move.play(
          plate,
          [
            { left: was.left - box.left + 'px', right: box.right - was.right + 'px' },
            { left: to.left - box.left + 'px', right: box.right - to.right + 'px' },
          ],
          { duration: Move.time('slide'), easing: Move.value('decelerate') },
        );
      }
    } else {
      paint();
    }
    row = rowOf();
    if (row) {
      row.parts = parts;
      row.wide = innerWidth;
    }
    fitFirst();
    focusOn(held);
  }
  function rowOf() {
    return view.old ? null : $('shell').querySelector(view.docked ? '.hx-dock .row' : '.hx-bar .group:nth-child(2)');
  }
  /** A name is a fraction of a pixel wide: its plate takes the next whole one, so that the buttons after it stand on whole pixels. */
  function paint() {
    put();
    HX.each('#shell .hive', function (h) {
      h.style.width = '';
      h.style.width = Math.ceil(h.getBoundingClientRect().width) + 'px';
    });
  }
  function put() {
    if (!view.docked || view.old) {
      Move.redraw($('crown'), '');
    }
    if (view.old) {
      Move.redraw(
        $('shell'),
        '<div class="old"><div class="hx-bar"><div class="side"><button type="button" class="o-start" data-do="back" aria-label="' +
          T('Put Hexway back', 'Remettre Hexway') +
          '">' +
          dots() +
          '</button><span class="o-find">' +
          Art.glyph('search', 14) +
          T('Search', 'Rechercher') +
          '</span>' +
          apps(24).slice(0, SECTIONS.length).map(HX.task).join('') +
          '</div><div class="side end">' +
          prefs() +
          '<button ' +
          statusAttrs('status') +
          ' class="cell status">' +
          HX.status() +
          '</button><span class="clock">' +
          HX.clock('premium', true) +
          '</span></div></div></div>',
      );
    } else if (view.docked) {
      var count = SECTIONS.length + 1 + Object.keys(view.added).length + view.hives.length,
        icon = Math.max(34, Math.min(48, Math.floor((innerWidth - 60) / count) - 8));
      Move.redraw(
        $('crown'),
        HX.topBar({
          name: title(view.here),
          count: view.shelf.length || '',
          prefs: prefs(),
          live: {
            status: statusAttrs('status'),
            notch:
              'type="button" id="notch" data-do="shelf" aria-expanded="' +
              (view.pop === 'shelf') +
              '" aria-label="' +
              T('Shelf, ', '\u00c9tag\u00e8re, ') +
              view.shelf.length +
              T(' files', ' fichiers') +
              '"',
          },
          brief: innerWidth < 1180,
        }),
      );
      Move.redraw(
        $('shell'),
        HX.dock({
          icon: icon,
          magnify: true,
          items: [{ id: 'start', open: view.pop === 'panel', attrs: startAttrs(), tip: T('Start', 'D\u00e9marrer') }, '|'].concat(
            view.hives.map(function (h) {
              return {
                icon: monogram(h),
                tip: safe(h.name),
                marks: h.members.length,
                here: view.staged && view.staged.hive === h.id,
                attrs: hiveAttrs(h),
              };
            }),
            apps(48),
          ),
        }),
      );
      HX.wireDocks($('shell'));
    } else {
      var room = innerWidth - 44 * (Object.keys(view.added).length + 2 * view.hives.length);
      Move.redraw(
        $('shell'),
        HX.bar({
          look: view.look,
          field: room > 1240,
          open: view.pop === 'panel',
          hives: view.hives.map(plate).join(''),
          apps: apps(24),
          prefs: prefs(),
          meters: innerWidth > 1360,
          live: { start: startAttrs(), status: statusAttrs('status'), clock: statusAttrs() },
          tray: innerWidth > 1360,
          bell: innerWidth > 1180,
        }),
      );
    }
  }
  /** On a screen too low for the first window, the scroll link and the bar, the link goes. */
  function fitFirst() {
    var first = $('desk').querySelector('.first');
    if (phone() || view.staged) {
      return;
    }
    first.classList.remove('low');
    first.classList.toggle('low', first.offsetHeight > innerHeight + 1);
  }

  // ---- The page's own parts ----
  function drawPage() {
    HX.each('#desk .win[id]', function (w) {
      Move.redraw(w.querySelector(':scope > .title'), Parts.heading(w.id, w.classList.contains('min')));
    });
    Move.redraw($('icons'), fileIcon('setup') + fileIcon('source'));
    drawChoices();
    Move.redraw(
      $('forms'),
      pair(
        [
          ['bar', T('Bar', 'Barre')],
          ['dock', 'Dock'],
        ],
        'data-form',
        view.docked ? 'dock' : 'bar',
      ),
    );
    $('float').textContent = view.docked
      ? T('Make it a bar again', 'Revenir \u00e0 la barre')
      : T("Turn this page's bar into a dock", 'Changer la barre de cette page en dock');
    $('back').textContent = view.old
      ? T('Put Hexway back on this page', 'Remettre Hexway sur cette page')
      : T('Bring back the Windows taskbar on this page', 'Revenir \u00e0 la barre des t\u00e2ches Windows sur cette page');
    Move.redraw(
      $('try'),
      [T('240 x 18%', '240 x 18 %'), T('10 km in mi', '10 km en mi'), '#2F7F6B', 'console']
        .map(function (q) {
          return '<button type="button" data-ask="' + q + '">' + q + '</button>';
        })
        .join(''),
    );
    Move.redraw($('pocket'), phone() ? HX.plainStart(12) : '');
    Move.redraw($('ring-home'), ringOf(0, 0));
    drawGroups();
    drawFiles();
    drawMods();
    drawPictures();
  }
  /** Each preview is sealed off, so that the page's own look does not reach it. */
  function drawChoices() {
    if (!$('choices').firstChild) {
      $('choices').innerHTML = [
        ['premium', 'Premium'],
        ['console', 'Console'],
        ['glass', T('Glass', 'Verre')],
      ]
        .map(function (l) {
          return (
            '<button type="button" class="choice" data-pick="' +
            l[0] +
            '"><span class="mini" aria-hidden="true"></span><b>' +
            l[1] +
            '</b></button>'
          );
        })
        .join('');
      HX.each('#choices .mini', function (m) {
        var look = m.parentNode.dataset.pick;
        m.attachShadow({ mode: 'open' }).innerHTML =
          '<link rel="stylesheet" href="' +
          document.querySelector('link[href*="hexway.css"]').href +
          '"><style>.hx-bar { position: absolute; left: 0; bottom: 0; width: 460px; }</style><div data-theme="' +
          HX.state.theme +
          '"><div class="hx" data-look="' +
          look +
          '">' +
          HX.bar({
            look: look,
            apps: [{ id: 'files', marks: 1 }, { id: 'browser', here: true }, { id: 'mail' }, { id: 'music', marks: 2 }],
          }) +
          '</div></div>' +
          Art.DEFS;
      });
    }
    HX.each('#choices .choice', function (b) {
      b.setAttribute('aria-pressed', String(b.dataset.pick === view.look));
    });
  }
  function pair(options, attr, now) {
    return options
      .map(function (o) {
        return '<button type="button" ' + attr + '="' + o[0] + '" aria-pressed="' + (o[0] === now) + '">' + o[1] + '</button>';
      })
      .join('');
  }
  function drawMods() {
    var markup = Parts.mods(view.added);
    if ($('mods').markup !== markup) {
      Move.glide($('mods'), '.acts button', function () {
        Move.redraw($('mods'), markup);
      });
    }
  }
  var shownPicture = 0;
  /** The next picture comes in over the last once it is loaded. */
  function drawPictures() {
    var i = view.picture,
      figure = $('pictures').querySelector('figure');
    figure.tabIndex = phone() ? 0 : -1;
    if (i === shownPicture) {
      return;
    }
    shownPicture = i;
    HX.each('#pictures [data-picture]', function (a) {
      if (+a.dataset.picture === i) {
        a.setAttribute('aria-current', 'true');
      } else {
        a.removeAttribute('aria-current');
      }
    });
    var next = new Image(1600, 1000);
    next.src = Parts.pictureFile(i);
    next.alt = word(PICTURES[i].alt);
    next.className = 'next';
    figure.appendChild(next);
    (next.decode ? next.decode() : Promise.resolve())
      .catch(function () {})
      .then(function () {
        if (figure.lastElementChild !== next) {
          next.remove();
          return;
        }
        Move.play(next, [{ opacity: 0 }, { opacity: 1 }], { duration: Move.time('slide') }, function () {
          while (next.previousElementSibling) {
            next.previousElementSibling.remove();
          }
          next.className = '';
        });
      });
  }
  function ringOf(x, y) {
    if (phone()) {
      return HX.plainRing(view.look, x, y, 0);
    }
    var dark = HX.state.theme === 'dark',
      items = [
        ['start', T('Start', 'D\u00e9marrer'), 'routine'],
        ['theme', dark ? T('Light', 'Clair') : T('Dark', 'Sombre'), 'contrast'],
        ['look', T('Next look', 'Autre style'), 'pick'],
        ['lang', HX.state.lang === 'fr' ? 'English' : 'Fran\u00e7ais', 'language'],
        ['form', view.docked ? T('Bar', 'Barre') : 'Dock', 'dock'],
        ['modules', 'Modules', 'hive'],
        ['download', T('Download', 'T\u00e9l\u00e9charger'), 'down'],
        ['reset', T('Put all back', 'Tout remettre'), 'back'],
      ];
    return HX.ring({
      x: x,
      y: y,
      look: view.look,
      attrs: 'role="group" aria-label="' + T('Quick ring', 'Anneau rapide') + '"',
      items: items.map(function (i) {
        return { name: i[1], glyph: i[2], attrs: 'type="button" data-do="' + i[0] + '"' };
      }),
    });
  }

  // ---- Focus: a redraw replaces the button that was pressed, so it is found again by what it does ----
  function keyOf(el, inside) {
    if (!el || el === body || !el.closest || (inside && !el.closest(inside))) {
      return '';
    }
    if (el.id) {
      return '#' + el.id;
    }
    var holder = el.closest('[id]'),
      attr = Array.prototype.find.call(el.attributes, function (a) {
        return /^data-(?!drag|seat|look)/.test(a.name) && a.value;
      });
    return holder && attr ? '#' + holder.id + ' [' + attr.name + '="' + attr.value + '"]' : '';
  }
  function focusOn(key) {
    var el = key && document.querySelector(key);
    if (el) {
      el.focus({ preventScroll: true });
    }
    return !!el;
  }

  // ---- The chip beside Start: what was just done, and the way back ----
  /** buttons: [words, run] pairs. html: drawn before the words. */
  function chip(words, buttons, html) {
    var c = $('chip'),
      side = [0, view.docked && !view.old ? -1 : 1];
    if (!words) {
      Move.hide(c, 'chip', side);
      return;
    }
    Move.show(c, 'chip', side);
    c.innerHTML = (html || '') + '<span class="words"></span>';
    c.querySelector('.words').textContent = words;
    (buttons || [])
      .concat([
        [
          null,
          function () {
            chip(null);
          },
        ],
      ])
      .forEach(function (b) {
        var el = document.createElement('button');
        el.type = 'button';
        el.innerHTML = b[0] || Art.glyph('close', 14);
        if (!b[0]) {
          el.setAttribute('aria-label', T('Close', 'Fermer'));
        }
        el.addEventListener('click', function (e) {
          e.stopPropagation();
          chip(null);
          b[1]();
        });
        c.appendChild(el);
      });
  }

  // ---- Popups: one at a time, Esc closes, the focus goes back where it was ----
  var POPS = {
      panel: function () {
        drawStart();
      },
      quick: function () {
        drawQuick();
      },
      name: function () {
        drawName();
      },
      shelf: function () {
        drawShelf();
      },
      board: function () {
        P.drawBoard();
      },
    },
    opener = '';
  /** The side a popup opens from: the bar's or the dock's, or the bar at the top. */
  function side(which) {
    return [0, which === 'quick' && view.docked && !view.old ? -1 : 1];
  }
  function lower(which, done) {
    if (which === 'shelf') {
      Move.unfold($(which), false, done);
    } else {
      Move.hide($(which), 'panel', side(which), done);
    }
  }
  function raise(which) {
    if (which === 'shelf') {
      Move.unfold($(which), true);
    } else {
      Move.show($(which), 'panel', side(which));
    }
  }
  function open(which, first) {
    if (view.pop) {
      if (view.pop !== which) {
        lower(view.pop);
      }
    } else {
      opener = keyOf(document.activeElement);
    }
    if (which === 'panel' && $('ask')) {
      $('ask').value = '';
    }
    view.pop = which;
    POPS[which]();
    chip(null);
    var el = $(which);
    raise(which);
    drawShell();
    var f = el.querySelector(first || 'input,button');
    if (f) {
      f.focus({ preventScroll: true });
      if (f.select) {
        f.select();
      }
    }
  }
  function close(refocus) {
    if (!view.pop) {
      return;
    }
    clearInterval(typing);
    lower(view.pop);
    view.pop = '';
    drawShell();
    if (refocus) {
      focusOn(opener);
    }
  }
  function toggle(which) {
    if (view.pop === which) {
      close(true);
    } else {
      open(which);
    }
  }
  /** A dialog holds the page still behind it. */
  function modal(id) {
    ['ask-run', 'shot', 'tool'].forEach(function (d) {
      if ($(d) && d !== id) {
        if (d === 'tool') {
          $(d).remove();
        } else {
          Move.hide($(d), 'menu', [0, 0]);
        }
      }
    });
    ['desk', 'shell', 'crown', 'shelf', 'chip'].forEach(function (x) {
      $(x).inert = !!id;
    });
    if (id && $(id) && id !== 'tool') {
      Move.show($(id), 'menu', [0, 1]);
    }
  }

  function drawQuick() {
    function line(name, options, attr, now) {
      return '<div class="line"><span>' + name + '</span><span class="pair">' + pair(options, attr, now) + '</span></div>';
    }
    Move.redraw(
      $('quick'),
      line(
        T('Theme', 'Th\u00e8me'),
        [
          ['dark', T('Dark', 'Sombre')],
          ['light', T('Light', 'Clair')],
        ],
        'data-set-theme',
        HX.state.theme,
      ) +
        '<div class="line"><span>' +
        T('Language', 'Langue') +
        '</span><span class="pair">' +
        Parts.languages() +
        '</span></div>' +
        line(
          T('Look', 'Style'),
          [
            ['premium', 'Premium'],
            ['console', 'Console'],
            ['glass', T('Glass', 'Verre')],
          ],
          'data-pick',
          view.look,
        ) +
        line(
          T('Form', 'Forme'),
          [
            ['bar', T('Bar', 'Barre')],
            ['dock', 'Dock'],
          ],
          'data-form',
          view.docked ? 'dock' : 'bar',
        ) +
        '<button type="button" class="plain small wide" data-do="reset">' +
        T('Put this page back as it was', 'Remettre cette page comme avant') +
        '</button>',
    );
  }

  // ---- Start: contents, search, answers ----
  function tiles() {
    var list = SECTIONS.map(function (s) {
      return {
        icon: s.icon(36),
        name: word(s.name),
        note: s.note && word(s.note),
        wide: !!s.note,
        attrs: 'type="button" data-go="' + s.id + '"',
      };
    });
    list.push({
      icon: HX.mine(HX.g24('down', 24), '#F28C28', '#B0540A', 36),
      name: T('Download', 'T\u00e9l\u00e9charger'),
      attrs: 'type="button" data-do="download"',
    });
    MODULES.forEach(function (m) {
      if (view.added[m.id]) {
        list.push({ icon: Art.moduleLogo(m.id, 36), name: m.name, attrs: 'type="button" data-use="' + m.id + '"' });
      }
    });
    return list;
  }
  /** What a search also finds: the page's own actions, each with its other names. */
  function actions() {
    var dark = HX.state.theme === 'dark',
      icon = function (glyph) {
        return HX.mine(g(glyph), '#8C96A5', '#4A5362', 36);
      },
      act = function (name, words, glyph, attrs) {
        return {
          name: name,
          also: words,
          note: T('Action', 'Action'),
          wide: true,
          icon: icon(glyph),
          attrs: 'type="button" ' + attrs,
        };
      };
    return [
      act(
        dark ? T('Light theme', 'Th\u00e8me clair') : T('Dark theme', 'Th\u00e8me sombre'),
        'theme mode dark light',
        dark ? 'sun' : 'moon',
        'data-do="theme"',
      ),
      act(T('Fran\u00e7ais', 'English'), 'language langue french anglais', 'page', 'data-do="lang"'),
      act(T('Premium look', 'Style Premium'), 'look', 'sliders', 'data-pick="premium"'),
      act(T('Console look', 'Style Console'), 'look', 'sliders', 'data-pick="console"'),
      act(T('Glass look', 'Style Verre'), 'look glass', 'sliders', 'data-pick="glass"'),
      act(
        view.docked ? T('Make it a bar', 'Revenir \u00e0 la barre') : T('Make it a dock', 'Passer en dock'),
        'dock bar form',
        'taskbar',
        'data-do="form"',
      ),
      act(T('Run the routine', 'Lancer la routine'), 'routine', 'sequence', 'data-do="routine"'),
      act(T('Put this page back', 'Remettre la page'), 'reset undo', 'reset', 'data-do="reset"'),
    ];
  }
  function drawStart() {
    Move.redraw(
      $('panel'),
      HX.start({
        page: T('This page', 'Cette page'),
        all: T('Contents', 'Sommaire'),
        tiles: tiles(),
        rows: 8,
        person: T('You, visiting', 'Vous, en visite'),
        input:
          'id="ask" autocomplete="off" spellcheck="false" aria-label="' +
          T('Search this page, or ask a sum', 'Chercher dans la page, ou poser un calcul') +
          '" placeholder="' +
          T('Search this page, or type 12 x 7', 'Chercher ici, ou taper 12 x 7') +
          '"',
        side: [
          {
            glyph: HX.state.theme === 'dark' ? 'sun' : 'moon',
            name: HX.state.theme === 'dark' ? T('Light theme', 'Th\u00e8me clair') : T('Dark theme', 'Th\u00e8me sombre'),
            attrs: 'type="button" data-do="theme"',
          },
          { glyph: 'page', name: HX.state.lang === 'fr' ? 'English' : 'Fran\u00e7ais', attrs: 'type="button" data-do="lang"' },
          '|',
          { glyph: 'download', name: T('Download', 'T\u00e9l\u00e9charger'), attrs: 'type="button" data-do="download"' },
          { glyph: 'folder', name: T('Source code', 'Code source'), attrs: 'type="button" data-do="source"' },
          '|',
          { glyph: 'reset', name: T('Put this page back', 'Remettre la page'), attrs: 'type="button" data-do="reset"' },
        ],
        foot: ' ',
        attrs: 'role="dialog" aria-label="' + T('Start', 'D\u00e9marrer') + '"',
      }),
      true,
    );
    if ($('ask').value) {
      search($('ask').value);
    }
  }
  var fold = function (s) {
    return s
      .toLowerCase()
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '');
  };
  var UNITS = {
    km: ['mi', 0.621371],
    mi: ['km', 1.609344],
    kg: ['lb', 2.204623],
    lb: ['kg', 0.45359237],
    cm: ['in', 0.393701],
    in: ['cm', 2.54],
    m: ['ft', 3.28084],
    ft: ['m', 0.3048],
  };
  function show(n) {
    return Number(n.toFixed(4)).toLocaleString(HX.state.lang === 'fr' ? 'fr-FR' : 'en-GB', { maximumFractionDigits: 4 });
  }
  /** A sum by hand: + - x / ( ) and a percent, never handed to the browser to run. */
  function sum(text) {
    var plain = text.replace(/,/g, '.').replace(/x/gi, '*').replace(/\s/g, ''),
      tokens = plain.match(/\d+\.?\d*|[-+*\/()%]/g),
      i = 0;
    if (!tokens || tokens.length < 3 || tokens.join('') !== plain) {
      return null;
    }
    function atom() {
      var t = tokens[i++],
        v;
      if (t === '(') {
        v = add();
        i += 1;
      } else if (t === '-') {
        v = -atom();
      } else {
        v = parseFloat(t);
      }
      if (tokens[i] === '%') {
        i += 1;
        v /= 100;
      }
      return v;
    }
    function times() {
      var v = atom();
      while (tokens[i] === '*' || tokens[i] === '/') {
        v = tokens[i++] === '*' ? v * atom() : v / atom();
      }
      return v;
    }
    function add() {
      var v = times();
      while (tokens[i] === '+' || tokens[i] === '-') {
        v = tokens[i++] === '+' ? v + times() : v - times();
      }
      return v;
    }
    var out = add();
    return i === tokens.length && isFinite(out) ? out : null;
  }
  function answer(q) {
    var colour = /^#([0-9a-f]{6})$/i.exec(q.trim());
    if (colour) {
      var n = parseInt(colour[1], 16);
      return [
        '<i style="background:' + q.trim() + '"></i>rgb(' + [n >> 16, (n >> 8) & 255, n & 255].join(', ') + ')',
        T('Colour', 'Couleur'),
      ];
    }
    var unit = /^([\d.,]+)\s*(km|mi|kg|lb|cm|in|m|ft)(\s+(in|to|en)\s*\w*)?$/i.exec(q.trim());
    if (unit) {
      var u = UNITS[unit[2].toLowerCase()];
      return [show(parseFloat(unit[1].replace(',', '.')) * u[1]) + ' ' + u[0], q];
    }
    var value = sum(q);
    return value === null ? null : [show(value), q + ' ='];
  }
  function search(q) {
    var area = $('panel').querySelector('.body'),
      said = q && answer(q),
      has = function (t) {
        return fold(t.name + ' ' + (t.note || '') + ' ' + (t.also || '')).indexOf(fold(q.trim())) >= 0;
      };
    var found = q
        ? tiles()
            .filter(has)
            .concat(said ? [] : actions().filter(has))
        : tiles(),
      holder = document.createElement('div');
    holder.innerHTML = HX.start({
      page: q ? T('Results', 'R\u00e9sultats') : T('This page', 'Cette page'),
      all: q ? ' ' : T('Contents', 'Sommaire'),
      tiles: found,
      rows: 8,
      side: [],
    });
    var was = !!area.querySelector('.answer');
    Move.glide(area, '.tile', function () {
      Move.redraw(area, q && !found.length ? '' : holder.querySelector('.body').innerHTML, true);
    });
    if (said) {
      area.insertAdjacentHTML('afterbegin', '<div class="answer" role="status"><b>' + said[0] + '</b><span></span></div>');
      area.querySelector('.answer span').textContent = said[1];
      if (!was) {
        Move.play(
          area.querySelector('.answer'),
          [
            { opacity: 0, transform: Move.travels() ? 'translateY(' + Move.time('menu-enter-travel') + 'px)' : 'none' },
            { opacity: 1, transform: 'none' },
          ],
          { duration: Move.time('menu-enter'), easing: Move.value('decelerate') },
        );
      }
    } else if (q && !found.length) {
      area.insertAdjacentHTML(
        'afterbegin',
        '<div class="answer" role="status">' + T('Nothing here by that name.', 'Rien ici sous ce nom.') + '</div>',
      );
    }
  }
  var typing = 0;
  /** An example types itself, a letter at a time; under reduced motion it is there at once. */
  function type(q) {
    open('panel');
    var at = 0,
      field = $('ask');
    if (still()) {
      field.value = q;
      search(q);
      return;
    }
    typing = setInterval(function () {
      var f = $('ask');
      if (!f || f.value !== q.slice(0, at)) {
        clearInterval(typing);
        return;
      }
      at += 1;
      f.value = q.slice(0, at);
      search(f.value);
      if (at === q.length) {
        clearInterval(typing);
      }
    }, 60);
  }

  // ---- Windows: going to one, minimizing, placing over the page ----
  function buttonOf(id) {
    return document.querySelector('#shell [data-go="' + id + '"]');
  }
  /** What stands under a window that opens or closes slides with it. */
  function flow(but, change) {
    var all = Array.prototype.filter.call(document.querySelectorAll('#desk .win[id]'), function (w) {
        return w !== but;
      }),
      from = all.map(function (w) {
        return w.getBoundingClientRect();
      });
    change();
    all.forEach(function (w, i) {
      var to = w.getBoundingClientRect();
      if (Math.abs(to.top - from[i].top) > 0.5) {
        Move.travel(w, from[i]);
      }
    });
  }
  function minimize(id, on) {
    var w = $(id);
    if (w.classList.contains('min') === on) {
      return;
    }
    flow(w, function () {
      if (on) {
        Move.leave(w, buttonOf(id));
      }
      w.classList.toggle('min', on);
    });
    drawPage();
    drawShell();
    if (!on) {
      Move.rise(w, buttonOf(id));
    }
  }
  function go(id) {
    var w = $(id),
      wasHere = view.here === id && view.pop !== 'panel';
    close();
    if (w.classList.contains('placed')) {
      HX.each('#desk .win[id].placed', function (x) {
        x.style.zIndex = x === w ? 21 : 20;
      });
      view.here = id;
      drawShell();
      return;
    }
    var staged = !!view.staged;
    putBack();
    if (wasHere && !staged && !w.classList.contains('min')) {
      minimize(id, true);
      return;
    }
    minimize(id, false);
    view.here = id;
    drawShell();
    w.scrollIntoView({ block: w.offsetHeight > innerHeight - 120 ? 'start' : 'center', behavior: still() ? 'auto' : 'smooth' });
  }
  /** The chip keeps a line of its own: above the bar, or under the dock's top bar.
      zone: x, y, width, height, as parts of the room between Hexway's edges. The window leaves its place in the page held. */
  function place(id, zone, later) {
    var w = $(id),
      from = w.getBoundingClientRect(),
      css = getComputedStyle(w),
      hold = document.createElement('div');
    if (!view.staged) {
      view.staged = { y: scrollY, hive: 0 };
      scrollTo({ top: scrollY, behavior: 'instant' });
    }
    if (!w.classList.contains('placed')) {
      hold.className = 'hold';
      hold.style.cssText = 'height:' + w.offsetHeight + 'px;width:' + w.offsetWidth + 'px;margin:' + css.margin;
      w.parentNode.insertBefore(hold, w);
    }
    var top = view.docked ? 96 : 8,
      room = innerHeight - top - (view.docked ? 96 : 104),
      wide = innerWidth - 16,
      gap = 8;
    w.classList.remove('min', 'away');
    w.classList.add('placed');
    w.style.zIndex = 20;
    w.style.left = 8 + zone[0] * wide + (zone[0] ? gap / 2 : 0) + 'px';
    w.style.top = top + zone[1] * room + (zone[1] ? gap / 2 : 0) + 'px';
    w.style.width = zone[2] * wide - (zone[2] < 1 ? gap / 2 : 0) + 'px';
    w.style.height = zone[3] * room - (zone[3] < 1 ? gap / 2 : 0) + 'px';
    if (!later) {
      Move.travel(w, from);
    }
  }
  function putBack(tell) {
    if (!view.staged) {
      return;
    }
    var y = view.staged.y,
      placed = Array.prototype.map.call(document.querySelectorAll('#desk .win[id].placed'), function (w) {
        return [w, w.getBoundingClientRect()];
      }),
      away = Array.prototype.slice.call(document.querySelectorAll('#desk .win[id].away'));
    view.staged = null;
    HX.each('#desk .win[id].placed', function (w) {
      w.classList.remove('placed');
      ['left', 'top', 'width', 'height', 'zIndex'].forEach(function (k) {
        w.style[k] = '';
      });
    });
    HX.each('#desk .win[id].away', function (w) {
      w.classList.remove('away');
    });
    HX.each('.hold', function (h) {
      h.remove();
    });
    if (Math.abs(scrollY - y) < 60) {
      scrollTo({ top: y, behavior: 'instant' });
    }
    drawPage();
    drawShell();
    Move.travelAll(placed);
    away.forEach(function (w) {
      Move.rise(w, buttonOf(w.id));
    });
    if (tell) {
      chip(T('The windows are back where they were.', 'Les fen\u00eatres ont repris leur place.'));
    }
  }

  // ---- Hives ----
  var TINTS = ['#3E6680', '#6E4650', '#4A6B4F', '#5C5185', '#5F6440', '#3F6B66'],
    made = 0;
  function windows(n) {
    return n === 1 ? T('1 window', '1 fen\u00eatre') : n + T(' windows', ' fen\u00eatres');
  }
  function newHive(ids, silent) {
    var before = JSON.stringify(view.hives);
    leaveHives(ids);
    var tint =
        TINTS.find(function (t) {
          return !view.hives.some(function (h) {
            return h.tint === t;
          });
        }) || TINTS[0],
      base = T('Hive', 'Ruche'),
      name = base,
      n = 2;
    while (
      view.hives.some(function (h) {
        return h.name === name;
      })
    ) {
      name = base + ' ' + n++;
    }
    view.hives.push({ id: ++made, name: name, tint: tint, members: ids.slice() });
    view.naming = made;
    putBack();
    drawPage();
    drawShell();
    if (!silent) {
      open('name', 'input');
    }
    undoHive = function () {
      view.hives = JSON.parse(before);
      close();
      drawPage();
      drawShell();
    };
  }
  var undoHive = null;
  function leaveHives(ids) {
    view.hives.forEach(function (h) {
      h.members = h.members.filter(function (m) {
        return ids.indexOf(m) < 0;
      });
    });
    view.hives = view.hives.filter(function (h) {
      return h.members.length;
    });
  }
  function addTo(h, id) {
    var before = JSON.stringify(view.hives);
    if (h.members.indexOf(id) >= 0) {
      return;
    }
    leaveHives([id]);
    h.members.push(id);
    if (view.hives.indexOf(h) < 0) {
      view.hives.push(h);
    }
    putBack();
    drawPage();
    drawShell();
    chip(
      T(title(id) + ' added to ' + h.name + '.', 'Fen\u00eatre ' + title(id) + ' ajout\u00e9e \u00e0 la ruche ' + h.name + '.'),
      [
        [
          T('Bring forward', 'Activer'),
          function () {
            forward(h.id);
          },
        ],
        [
          T('Undo', 'Annuler'),
          function () {
            view.hives = JSON.parse(before);
            drawPage();
            drawShell();
          },
        ],
      ],
    );
  }
  /** One half each for two, a half and two quarters for three, then an even grid. */
  function zones(n) {
    if (n === 1) {
      return [[0.15, 0, 0.7, 1]];
    }
    if (n === 2) {
      return [
        [0, 0, 0.5, 1],
        [0.5, 0, 0.5, 1],
      ];
    }
    if (n === 3) {
      return [
        [0, 0, 0.5, 1],
        [0.5, 0, 0.5, 0.5],
        [0.5, 0.5, 0.5, 0.5],
      ];
    }
    var cols = Math.ceil(Math.sqrt(n)),
      rows = Math.ceil(n / cols),
      out = [];
    for (var i = 0; i < n; i += 1) {
      var row = Math.floor(i / cols),
        across = row === rows - 1 ? n - cols * (rows - 1) : cols;
      out.push([(i % cols) / across, row / rows, 1 / across, 1 / rows]);
    }
    return out;
  }
  function forward(id) {
    var h = hive(id);
    if (!h) {
      return;
    }
    if (view.staged && view.staged.hive === h.id) {
      putBack(true);
      return;
    }
    stop();
    putBack();
    close();
    var spots = zones(h.members.length),
      moves = h.members.map(function (m) {
        return [$(m), $(m).getBoundingClientRect()];
      }),
      others = SECTIONS.filter(function (s) {
        return h.members.indexOf(s.id) < 0;
      }).map(function (s) {
        return $(s.id);
      });
    Move.sink(others, buttonOf);
    h.members.forEach(function (m, i) {
      place(m, spots[i], true);
    });
    others.forEach(function (w) {
      w.classList.add('away');
    });
    view.staged.hive = h.id;
    view.here = h.members[0];
    drawPage();
    drawShell();
    Move.travelAll(moves);
    var rest = SECTIONS.length - h.members.length;
    chip(
      h.name +
        T(': ', ' : ') +
        (rest === 1
          ? T('1 window minimized', '1 fen\u00eatre r\u00e9duite')
          : rest + T(' windows minimized', ' fen\u00eatres r\u00e9duites')) +
        T('. Scrolling puts them back too.', '. Faire d\u00e9filer les remet aussi.'),
      [
        [
          T('Put back', 'Remettre en place'),
          function () {
            putBack();
            focusOn('[data-hive="' + id + '"]');
          },
        ],
      ],
    );
  }
  function drawName() {
    var h = hive(view.naming),
      spot = document.querySelector('#shell [data-hive="' + h.id + '"]'),
      left = spot ? spot.getBoundingClientRect().left : 8;
    $('name').style.left = Math.max(8, Math.min(left, innerWidth - 308)) + 'px';
    if ($('name').dataset.of !== String(h.id)) {
      $('name').dataset.of = h.id;
      $('name').innerHTML = '';
    }
    var markup =
      '<label>' +
      T('Name', 'Nom') +
      '<input id="hive-name" maxlength="40" autocomplete="off" value="' +
      safe(h.name) +
      '"></label><div class="tints" role="group" aria-label="' +
      T('Colour', 'Couleur') +
      '">' +
      TINTS.map(function (t, i) {
        return (
          '<button type="button" data-tint="' +
          t +
          '" aria-label="' +
          T('Colour ', 'Couleur ') +
          (i + 1) +
          '" aria-pressed="' +
          (t === h.tint) +
          '"><span class="cellhex" style="--tint:' +
          t +
          '"></span></button>'
        );
      }).join('') +
      '</div>' +
      '<div style="display:flex;gap:8px"><button type="button" class="go small" data-hive="' +
      h.id +
      '">' +
      T('Bring forward', 'Activer') +
      '</button><button type="button" class="plain small" data-unhive="' +
      h.id +
      '">' +
      T('Delete hive', 'Supprimer la ruche') +
      '</button></div>';
    Move.redraw($('name'), markup);
  }
  function drawGroups() {
    Move.redraw(
      $('hive-make'),
      '<fieldset class="ticks-list"><legend class="sr">' +
        T('Open windows', 'Fen\u00eatres ouvertes') +
        '</legend>' +
        SECTIONS.map(function (s) {
          return (
            '<label>' +
            '<input type="checkbox" data-tick="' +
            s.id +
            '"' +
            (view.ticks[s.id] ? ' checked' : '') +
            '>' +
            s.icon(20) +
            word(s.name) +
            '</label>'
          );
        }).join('') +
        '</fieldset><button type="button" class="plain small" data-do="hive" id="create"></button>',
    );
    countTicks();
    Move.redraw(
      $('hive-list'),
      view.hives
        .map(function (h) {
          var on = view.staged && view.staged.hive === h.id;
          return (
            '<div class="hive-row">' +
            monogram(h) +
            '<b>' +
            safe(h.name) +
            '<small>' +
            h.members.map(title).join(', ') +
            '</small></b><button type="button" class="plain small" data-hive="' +
            h.id +
            '">' +
            (on ? T('Put back', 'Remettre en place') : T('Bring forward', 'Activer')) +
            '</button><button type="button" class="plain small" data-edit="' +
            h.id +
            '" aria-label="' +
            T('Edit ', 'Modifier ') +
            safe(h.name) +
            '">' +
            T('Edit', 'Modifier') +
            '</button></div>'
          );
        })
        .join(''),
    );
    if (view.hives.length) {
      $('hive-list').style.marginTop = '18px';
    }
    Move.redraw($('steps'), Parts.steps(run ? run.at : -1));
    $('run').textContent = T('Run it on this page', 'La lancer sur cette page');
    $('run').disabled = !!run;
  }
  function ticked() {
    return SECTIONS.map(function (s) {
      return s.id;
    }).filter(function (id) {
      return view.ticks[id];
    });
  }
  function countTicks() {
    var n = ticked().length;
    $('create').textContent = n
      ? T('Create (' + n + ')', 'Cr\u00e9er (' + n + ')')
      : T('Tick a window to make a hive of it', 'Cochez une fen\u00eatre pour en faire une ruche');
    $('create').disabled = !n;
  }

  // ---- The routine: listed in full before its first run, a step at a time on the chip, Stop at any moment ----
  var ROUTINE = ['Side by side', 'C\u00f4te \u00e0 c\u00f4te'];
  function askRun() {
    if (view.trusted) {
      start();
      return;
    }
    close();
    $('ask-run').innerHTML =
      '<h2 id="ask-title">' +
      T('Run ' + ROUTINE[0] + '?', 'Lancer ' + ROUTINE[1] + ' ?') +
      '</h2><p>' +
      T('It will do all of this, in order:', "Voici tout ce qui sera fait, dans l'ordre :") +
      '</p><ol class="steps">' +
      STEPS.map(function (s) {
        return '<li>' + stepWords(s) + '</li>';
      }).join('') +
      '</ol><p class="quiet">' +
      T(
        'Trust it, and it no longer asks while this page is open.',
        'Faites-lui confiance, et il ne demandera plus tant que cette page est ouverte.',
      ) +
      '</p><div class="get"><button type="button" class="go small" data-do="run-once">' +
      T('Run once', 'Lancer une fois') +
      '</button><button type="button" class="plain small" data-do="run-trust">' +
      T('Trust', 'Faire confiance') +
      '</button><button type="button" class="plain small" data-do="run-cancel">' +
      T('Cancel', 'Annuler') +
      '</button></div>';
    modal('ask-run');
    $('ask-run').querySelector('button').focus();
  }
  function start() {
    modal('');
    stop();
    putBack();
    run = { at: -1, timer: 0 };
    step();
    focusOn('#stop');
  }
  function step() {
    run.at += 1;
    if (run.at === STEPS.length) {
      run = null;
      drawPage();
      drawShell();
      ended(
        T(
          'Done. What opened stays open; scrolling puts it back.',
          'Termin\u00e9. Ce qui a \u00e9t\u00e9 ouvert le reste ; faire d\u00e9filer remet tout en place.',
        ),
      );
      return;
    }
    var s = STEPS[run.at],
      c = $('chip'),
      had = document.activeElement && document.activeElement.id === 'stop';
    Move.show(c, 'chip', [0, view.docked ? -1 : 1]);
    if (!c.querySelector('.stations')) {
      c.innerHTML = '';
    }
    Move.redraw(
      c,
      '<b>' +
        word(ROUTINE) +
        '</b><span>' +
        (s.wait ? T('Waiting 1 s', 'Attente de 1 s') : T('placing ', 'placement : ') + title(s.open)) +
        '</span><span class="stations" aria-hidden="true">' +
        STEPS.map(function (_, i) {
          return '<i class="' + (i < run.at ? 'done' : i === run.at ? 'now' : '') + '"></i>';
        }).join('') +
        '</span><button type="button" id="stop" data-do="stop">' +
        T('Stop', 'Arr\u00eater') +
        '</button>',
      true,
    );
    if (had) {
      focusOn('#stop');
    }
    if (s.open) {
      place(s.open, s.zone);
      view.here = s.open;
    }
    drawPage();
    drawShell();
    run.timer = setTimeout(step, s.wait ? 1000 : 900);
  }
  function stop(tell) {
    if (!run) {
      return;
    }
    clearTimeout(run.timer);
    var at = run.at + 1;
    run = null;
    drawPage();
    if (tell) {
      ended(
        T(
          'Stopped at step ' + at + ' of ' + STEPS.length + '; what opened stays open.',
          "Arr\u00eat\u00e9e \u00e0 l'\u00e9tape " + at + ' sur ' + STEPS.length + ' ; ce qui a \u00e9t\u00e9 ouvert le reste.',
        ),
      );
    }
  }
  function ended(words) {
    var at = document.activeElement,
      had = !at || at === body || at.id === 'stop';
    chip(words, [
      [
        T('Put windows back', 'Remettre les fen\u00eatres'),
        function () {
          putBack();
          focusOn('#run');
        },
      ],
    ]);
    if (had) {
      $('chip').querySelector('button').focus({ preventScroll: true });
    }
  }

  // ---- The shelf: links to files, in the notch of the dock's top bar ----
  var FILES = {
    setup: {
      name: ['Hexway Setup', 'Installer Hexway'],
      face: function () {
        return Parts.plate(Art.logo(48));
      },
    },
    source: {
      name: ['Source code', 'Code source'],
      face: function () {
        return HX.box('files');
      },
    },
    list: {
      name: ['Packing list.txt', 'Liste des cartons.txt'],
      face: function () {
        return '<span class="paper" style="--tag:#4F5D75"><b>TXT</b></span>';
      },
    },
  };
  function fileIcon(id, extra) {
    var f = FILES[id];
    return (
      '<button type="button" class="file' +
      (extra ? ' dropped' : '') +
      '" data-file="' +
      id +
      '" data-drag="file:' +
      id +
      '"' +
      (extra || '') +
      '>' +
      f.face() +
      '<span>' +
      word(f.name) +
      '</span></button>'
    );
  }
  function drawFiles() {
    var kept = view.shelf.indexOf('list') >= 0;
    Move.redraw(
      $('leave'),
      fileIcon('list') +
        '<span class="quiet">' +
        (view.docked
          ? T('Drag this file onto the notch, up there.', "Faites glisser ce fichier sur l'encoche, l\u00e0-haut.")
          : T('The shelf comes with the dock.', "L'\u00e9tag\u00e8re vient avec le dock.")) +
        '</span>' +
        '<button type="button" class="plain small" data-keep="list">' +
        (kept ? T('Take it off', 'La retirer') : T('Put it on the shelf', "Le poser sur l'\u00e9tag\u00e8re")) +
        '</button>',
    );
    Move.redraw(
      $('dropped'),
      view.out
        .map(function (o) {
          return fileIcon(o.id, ' style="left:' + o.x + 'px;top:' + o.y + 'px"');
        })
        .join(''),
    );
  }
  function drawShelf(aim) {
    Move.redraw(
      $('shelf'),
      '<div class="hx-shelf pop" role="group" aria-label="' +
        T('Shelf', '\u00c9tag\u00e8re') +
        '">' +
        '<div class="slots">' +
        (view.shelf.length
          ? view.shelf
              .map(function (id) {
                return (
                  '<div class="slot" data-drag="shelf:' +
                  id +
                  '"><div class="what">' +
                  FILES[id].face() +
                  '</div>' +
                  word(FILES[id].name) +
                  '<br><button type="button" data-take="' +
                  id +
                  '" aria-label="' +
                  T('Take out ', 'Sortir ') +
                  word(FILES[id].name) +
                  '">' +
                  T('Take out', 'Sortir') +
                  '</button></div>'
                );
              })
              .join('')
          : '<div class="empty">' +
            (aim ? T('Drop it here', 'Posez-le ici') : T('No files yet', "Aucun fichier pour l'instant")) +
            '</div>') +
        '</div>' +
        (view.shelf.length
          ? '<div class="foot"><span class="quiet">' +
            T('Drag a file out onto the wallpaper.', "Sortez un fichier sur le fond d'\u00e9cran.") +
            '</span><button type="button" data-do="clear">' +
            T('Clear', 'Vider') +
            '</button></div>'
          : '') +
        '</div>',
    );
  }
  function keep(id) {
    if (!view.docked || view.old) {
      Move.fade(function () {
        stand(true);
        keep(id);
      }, 'form');
      return;
    }
    var name = word(FILES[id].name);
    if (view.shelf.indexOf(id) < 0) {
      view.shelf.push(id);
    }
    drawPage();
    drawShell();
    if (view.pop === 'shelf') {
      drawShelf();
    }
    chip(name + T(' is on the shelf, in the notch at the top.', " est sur l'\u00e9tag\u00e8re, dans l'encoche en haut."), [
      [
        T('Open the shelf', "Ouvrir l'\u00e9tag\u00e8re"),
        function () {
          open('shelf', '[data-take]');
        },
      ],
      [
        T('Undo', 'Annuler'),
        function () {
          offShelf(id);
        },
      ],
    ]);
  }
  function offShelf(id) {
    view.shelf = view.shelf.filter(function (x) {
      return x !== id;
    });
    drawPage();
    drawShell();
    if (view.pop === 'shelf') {
      if (view.shelf.length) {
        drawShelf();
        $('shelf').querySelector('button').focus({ preventScroll: true });
      } else {
        close();
      }
    }
  }
  function takeOut(id, x, y) {
    var before = view.out.slice();
    view.out = view.out.filter(function (o) {
      return o.id !== id;
    });
    view.out.push({ id: id, x: x + scrollX, y: y + scrollY - $('desk').offsetTop });
    offShelf(id);
    chip(word(FILES[id].name) + T(" is on this page's desktop.", ' est sur le bureau de cette page.'), [
      [
        T('Undo', 'Annuler'),
        function () {
          view.out = before;
          keep(id);
        },
      ],
    ]);
  }
  function onWall(x, y) {
    return (
      x > 0 &&
      y > 40 &&
      x < innerWidth &&
      y < innerHeight - 100 &&
      !document.elementsFromPoint(x, y).some(function (e) {
        return e.closest('.win,.file,#shell,#crown,#shelf,.pop,.more');
      })
    );
  }
  function freeSpot() {
    for (var y = 60; y < innerHeight - 190; y += 24) {
      for (var x = innerWidth - 110; x > 8; x -= 24) {
        if (onWall(x, y) && onWall(x + 96, y) && onWall(x, y + 90) && onWall(x + 96, y + 90) && onWall(x + 48, y + 45)) {
          return [x, y];
        }
      }
    }
    return null;
  }

  // ---- Dragging: a button onto another makes a hive, a file goes onto the shelf and off it ----
  document.addEventListener('pointerdown', function (e) {
    var el = e.button === 0 && e.target.closest('[data-drag]');
    if (!el || e.target.closest('[data-take]') || view.old) {
      return;
    }
    var p = el.dataset.drag.split(':');
    drag = {
      kind: p[0],
      id: p[1],
      x: e.clientX,
      y: e.clientY,
      on: false,
      target: null,
      from: el,
      face: p[0] === 'win' ? section(p[1]).icon(36) : FILES[p[1]].face(),
    };
  });
  function tip(words, x, y) {
    var t = document.querySelector('.aim-tip:not(.leaving)');
    if (!words) {
      if (t) {
        Move.hide(t, 'hover', [0, 0], function () {
          t.remove();
        });
      }
      return;
    }
    if (!t) {
      t = document.createElement('div');
      t.className = 'aim-tip pop hx';
      t.hidden = true;
      body.appendChild(t);
      Move.show(t, 'hover', [0, 0]);
    }
    t.textContent = words;
    t.style.left = Math.max(80, Math.min(innerWidth - 80, x)) + 'px';
    t.style.top = y + 'px';
  }
  document.addEventListener('pointermove', function (e) {
    if (!drag) {
      return;
    }
    if (!drag.on) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) {
        return;
      }
      drag.on = true;
      body.classList.add('dragging');
      getSelection().removeAllRanges();
      chip(null);
      var ghost = document.createElement('div');
      ghost.id = 'ghost';
      ghost.innerHTML = drag.face;
      body.appendChild(ghost);
      Move.play(ghost, [{ opacity: 0 }, { opacity: 0.9 }], { duration: Move.time('hover-enter') });
      drag.from.classList.add('lifted');
      if (drag.kind === 'file' && view.docked) {
        if (view.pop && view.pop !== 'shelf') {
          lower(view.pop);
        }
        view.pop = 'shelf';
        drawShelf(true);
        raise('shelf');
      }
    }
    $('ghost').style.translate = e.clientX - 18 + 'px ' + (e.clientY - 18) + 'px';
    var under = document.elementFromPoint(e.clientX, e.clientY),
      target = null,
      words = '';
    HX.each('.armed', function (a) {
      a.classList.remove('armed');
    });
    $('shelf').classList.remove('over');
    if (drag.kind === 'win') {
      target = under && under.closest('#shell [data-go], #shell [data-hive]');
      if (target && target.dataset.go === drag.id) {
        target = null;
      }
      if (target) {
        var h = target.dataset.hive ? hive(target.dataset.hive) : hiveOf(target.dataset.go),
          box = target.getBoundingClientRect();
        if (h && h.members.indexOf(drag.id) >= 0) {
          target = null;
        } else {
          target.classList.add('armed');
          words = h
            ? T('Add ' + title(drag.id) + ' to ' + h.name, 'Ajouter ' + title(drag.id) + ' \u00e0 la ruche ' + h.name)
            : T('New hive', 'Nouvelle ruche');
          tip(words, box.left + box.width / 2, box.top - 48);
        }
      }
    } else {
      var overShelf = view.docked && under && under.closest('#shelf,#notch');
      if (drag.kind === 'file') {
        target = overShelf ? 'shelf' : null;
        $('shelf').classList.toggle('over', !!overShelf);
        words = view.docked ? '' : T('The shelf comes with the dock', "L'\u00e9tag\u00e8re vient avec le dock");
      } else {
        target = !overShelf && onWall(e.clientX, e.clientY) ? 'wall' : null;
        words = target
          ? T('Leave it here', 'Le laisser ici')
          : overShelf
            ? ''
            : T('Onto the wallpaper', "Sur le fond d'\u00e9cran");
      }
      if (words) {
        tip(words, e.clientX, e.clientY + 30);
      }
    }
    if (!words) {
      tip('');
    }
    drag.target = target;
    e.preventDefault();
  });
  /** land: where what was held goes; without it, back to where it came from. */
  function endDrag(land) {
    var d = drag,
      ghost = $('ghost'),
      home = d.from.isConnected ? d.from.getBoundingClientRect() : null;
    HX.each('.lifted', function (l) {
      l.classList.remove('lifted');
    });
    drag = null;
    tip('');
    body.classList.remove('dragging');
    HX.each('.armed', function (a) {
      a.classList.remove('armed');
    });
    $('shelf').classList.remove('over');
    if (ghost) {
      ghost.removeAttribute('id');
      ghost.className = 'ghost';
      if (land === 'here' || !(land || home)) {
        ghost.remove();
      } else {
        Move.fly(ghost, land || home);
      }
    }
    return d;
  }
  var dropped = 0;
  document.addEventListener('pointerup', function (e) {
    var d =
      drag && drag.on
        ? endDrag(
            drag.target === 'shelf'
              ? $('notch').getBoundingClientRect()
              : drag.target === 'wall'
                ? 'here'
                : drag.target
                  ? drag.target.getBoundingClientRect()
                  : null,
          )
        : (drag = null);
    if (!d) {
      return;
    }
    dropped = Date.now();
    if (d.kind === 'win' && d.target) {
      var h = d.target.dataset.hive ? hive(d.target.dataset.hive) : hiveOf(d.target.dataset.go);
      if (h) {
        addTo(h, d.id);
      } else {
        newHive([d.target.dataset.go, d.id]);
      }
    } else if (d.kind === 'file') {
      close();
      if (d.target) {
        keep(d.id);
      } else if (!view.docked) {
        chip(T('The shelf comes with the dock.', "L'\u00e9tag\u00e8re vient avec le dock."), [
          [
            T('Make it a dock', 'Passer en dock'),
            function () {
              form(true);
            },
          ],
        ]);
      }
    } else if (d.kind === 'shelf' && d.target) {
      close();
      takeOut(d.id, e.clientX - 48, e.clientY - 30);
    }
    drawShell();
  });
  document.addEventListener('pointercancel', function () {
    if (drag && drag.on) {
      endDrag();
      drawShell();
    }
    drag = null;
  });
  document.addEventListener('dragstart', function (e) {
    e.preventDefault();
  });

  // ---- Acting ----
  function pick(look) {
    if (look !== view.look || view.old) {
      Move.fade(function () {
        wear(look);
      }, 'look');
    }
  }
  function wear(look) {
    view.look = look;
    view.old = false;
    drawPage();
    drawShell();
    if (view.pop === 'quick') {
      drawQuick();
    }
  }
  function form(docked) {
    Move.fade(function () {
      stand(docked);
    }, 'form');
  }
  function stand(docked) {
    stop();
    putBack();
    view.docked = docked;
    view.old = false;
    if (view.pop === 'shelf') {
      close();
    }
    drawPage();
    drawShell();
    if (view.pop === 'quick') {
      drawQuick();
    }
  }
  function reset() {
    Move.fade(fresh, 'form');
  }
  function fresh() {
    stop();
    putBack();
    close();
    if (P.forget) {
      P.forget();
    }
    HX.each('#desk .win[id].min', function (w) {
      w.classList.remove('min');
    });
    var here = view.here;
    Object.keys(FRESH).forEach(function (k) {
      view[k] = JSON.parse(JSON.stringify(FRESH[k]));
    });
    view.here = here;
    drawPage();
    drawShell();
    chip(T('This page is as you found it.', "Cette page est comme vous l'avez trouv\u00e9e."));
  }
  /** The page's own link to the setup or the source. */
  function link(which) {
    return document.querySelector('#download [data-get="' + which + '"]');
  }
  var DO = {
    start: function () {
      toggle('panel');
    },
    quick: function () {
      toggle('quick');
    },
    shelf: function () {
      toggle('shelf');
    },
    reset: reset,
    theme: function () {
      HX.setTheme(HX.state.theme === 'dark' ? 'light' : 'dark');
    },
    lang: function () {
      document.querySelector('[data-lang]:not([aria-current])').click();
    },
    look: function () {
      pick({ premium: 'console', console: 'glass', glass: 'premium' }[view.look]);
    },
    form: function () {
      form(!view.docked);
    },
    modules: function () {
      view.here = '';
      go('modules');
    },
    download: function () {
      close();
      putBack();
      minimize('pc', false);
      $('download').scrollIntoView({ block: 'center', behavior: still() ? 'auto' : 'smooth' });
      $('download').querySelector('a').focus({ preventScroll: true });
    },
    source: function () {
      close();
      link('source').click();
    },
    back: function () {
      Move.fade(DO.swap, 'form');
    },
    swap: function () {
      stop();
      putBack();
      close();
      view.old = !view.old;
      drawPage();
      drawShell();
      if (view.old) {
        chip(T('This is what quitting Hexway looks like.', 'Voil\u00e0 ce que donne la fermeture de Hexway.'), [
          [
            T('Put Hexway back', 'Remettre Hexway'),
            function () {
              DO.back();
            },
          ],
        ]);
      }
    },
    hive: function () {
      newHive(ticked());
    },
    routine: askRun,
    'run-once': start,
    'run-trust': function () {
      view.trusted = true;
      start();
    },
    'run-cancel': function () {
      modal('');
      focusOn('#run');
    },
    stop: function () {
      stop(true);
    },
    clear: function () {
      var was = view.shelf.slice();
      view.shelf = [];
      close();
      drawPage();
      drawShell();
      chip(T('Shelf cleared', '\u00c9tag\u00e8re vid\u00e9e'), [
        [
          T('Undo', 'Annuler'),
          function () {
            view.shelf = was;
            drawPage();
            drawShell();
          },
        ],
      ]);
    },
  };
  function moduleOn(id, on) {
    var name = MODULES.find(function (m) {
      return m.id === id;
    }).name;
    if (on) {
      view.added[id] = true;
    } else {
      delete view.added[id];
      if (P.drop) {
        P.drop(id);
      }
    }
    drawMods();
    drawShell();
    chip(
      name +
        (on
          ? T(' is on the bar and in Start.', ' est sur la barre et dans D\u00e9marrer.')
          : T(' has left the bar and Start.', ' a quitt\u00e9 la barre et D\u00e9marrer.')),
      on
        ? [
            [
              T('Open it', "L'ouvrir"),
              function () {
                P.use(id);
              },
            ],
          ]
        : [
            [
              T('Undo', 'Annuler'),
              function () {
                moduleOn(id, true);
              },
            ],
          ],
    );
  }
  /** By the first of a button's own data attributes. */
  var ACT = {
    go: go,
    do: function (v) {
      DO[v]();
    },
    pick: pick,
    form: function (v) {
      form(v === 'dock');
    },
    ask: type,
    min: function (v) {
      if (view.staged) {
        putBack(true);
      } else {
        minimize(v, !$(v).classList.contains('min'));
      }
    },
    hive: forward,
    edit: function (v) {
      view.naming = +v;
      open('name', 'input');
    },
    tint: function (v) {
      hive(view.naming).tint = v;
      drawShell();
      drawPage();
      drawName();
    },
    unhive: function (v) {
      var h = hive(v),
        was = view.hives.slice();
      close();
      if (view.staged) {
        putBack();
      }
      view.hives = view.hives.filter(function (x) {
        return x !== h;
      });
      drawPage();
      drawShell();
      chip(
        T(
          'Deleted ' + h.name + '. Its windows were not touched.',
          'Ruche ' + h.name + " supprim\u00e9e. Ses fen\u00eatres n'ont pas boug\u00e9.",
        ),
        [
          [
            T('Undo', 'Annuler'),
            function () {
              view.hives = was;
              drawPage();
              drawShell();
            },
          ],
        ],
      );
    },
    mod: function (v) {
      moduleOn(v, !view.added[v]);
    },
    use: function (v) {
      close();
      P.use(v);
    },
    picture: function (v) {
      view.picture = +v;
      drawPictures();
    },
    keep: function (v) {
      if (view.shelf.indexOf(v) >= 0) {
        offShelf(v);
      } else {
        keep(v);
      }
    },
    take: function (v) {
      var s = freeSpot();
      if (s) {
        takeOut(v, s[0], s[1]);
      } else {
        offShelf(v);
        chip(T('Taken off the shelf', "Retir\u00e9 de l'\u00e9tag\u00e8re"));
      }
    },
    file: function (v) {
      if (v === 'list') {
        return;
      }
      link(v).click();
    },
  };
  document.addEventListener('click', function (e) {
    if (Date.now() - dropped < 80) {
      dropped = 0;
      e.preventDefault();
      return;
    }
    if (e.target.closest('#tool,#shot') || !e.target.isConnected) {
      return;
    }
    var ring = Move.up($('ring-here'));
    Move.hide($('ring-here'), 'menu', [0, 0]);
    var el = e.target.closest('button,a'),
      key = keyOf(el),
      name =
        el &&
        Object.keys(el.dataset).find(function (k) {
          return ACT[k];
        });
    if (el && el.dataset.lang) {
      otherLanguage(e, el);
      return;
    }
    // A screenshot's small copy is a link: it opens on its own only when asked to, with Ctrl or the middle button.
    if (el && el.dataset.picture) {
      if (e.ctrlKey || e.shiftKey || e.metaKey) {
        return;
      }
      e.preventDefault();
    }
    if (!name) {
      if (!e.target.closest('#panel,#quick,#name,#board,#shelf,#chip,[data-set-theme]')) {
        close();
      }
      if (ring) {
        drawShell();
      }
      return;
    }
    var popWas = view.pop;
    Move.hurry();
    ACT[name](el.dataset[name]);
    Move.after(function () {
      if ((popWas && view.pop === popWas && !$(popWas).contains(document.activeElement)) || document.activeElement === body) {
        focusOn(key);
      }
    });
  });
  document.addEventListener('change', function (e) {
    if (e.target.dataset.tick) {
      view.ticks[e.target.dataset.tick] = e.target.checked;
      countTicks();
    }
  });
  document.addEventListener('input', function (e) {
    if (e.target.id === 'ask') {
      search(e.target.value);
    }
    if (e.target.id === 'hive-name') {
      hive(view.naming).name = e.target.value.trim() || T('Hive', 'Ruche');
      drawShell();
      drawGroups();
    }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') {
      if (drag && drag.on) {
        var k = drag.kind;
        endDrag();
        if (k === 'file') {
          close();
        }
        drawShell();
      } else if (Move.up($('ring-here'))) {
        Move.hide($('ring-here'), 'menu', [0, 0]);
      } else if (Move.up($('ask-run'))) {
        DO['run-cancel']();
      } else if (Move.up($('shot'))) {
        P.closeShot();
      } else if (view.pop) {
        var made = view.pop === 'name';
        close(true);
        if (made && document.activeElement === body) {
          focusOn('#create');
        }
      } else if (run) {
        stop(true);
      } else if (view.staged) {
        putBack(true);
      } else {
        chip(null);
      }
    }
    if (e.key === 'Enter' && e.target.id === 'ask') {
      var first = $('panel').querySelector('.tile');
      e.preventDefault();
      if (first && !answer(e.target.value)) {
        first.click();
      }
    }
    if (e.key === 'Enter' && e.target.id === 'hive-name') {
      e.preventDefault();
      var h = hive(view.naming),
        undo = undoHive;
      close();
      chip(
        T('Hive ' + h.name + ', ' + windows(h.members.length) + '.', 'Ruche ' + h.name + ', ' + windows(h.members.length) + '.'),
        [
          [
            T('Bring forward', 'Activer'),
            function () {
              forward(h.id);
            },
          ],
        ].concat(undo ? [[T('Undo', 'Annuler'), undo]] : []),
      );
      undoHive = null;
      $('chip').querySelector('button').focus({ preventScroll: true });
    }
  });
  // A right-click on the wallpaper opens the ring, moved just far enough to stay on the screen; on a hive, its name and colour.
  document.addEventListener('contextmenu', function (e) {
    var h = e.target.closest('#shell [data-hive]');
    if (h) {
      e.preventDefault();
      ACT.edit(h.dataset.hive);
      return;
    }
    if (e.target.closest('.win,#shell,#crown,.pop,#panel,#tool,a,button,.hx-ring')) {
      return;
    }
    e.preventDefault();
    close();
    chip(null);
    $('ring-here').innerHTML = ringOf(
      Math.min(Math.max(e.clientX, 162), innerWidth - 162),
      Math.min(Math.max(e.clientY, 168), innerHeight - 168),
    );
    $('ring-here').hidden = true;
    Move.show($('ring-here'), 'menu', [0, 0]);
  });
  // The window nearest the middle of the screen is the one in front; of two side by side, the one last chosen.
  // The bar is not redrawn under a pressed button: the click would be lost.
  var waiting = false,
    pressed = false;
  addEventListener(
    'pointerdown',
    function () {
      pressed = true;
    },
    true,
  );
  ['pointerup', 'pointercancel'].forEach(function (k) {
    addEventListener(
      k,
      function () {
        pressed = false;
      },
      true,
    );
  });
  addEventListener(
    'scroll',
    function () {
      $('more').classList.toggle('left', scrollY > 24);
      if (view.staged && Math.abs(scrollY - view.staged.y) > 60) {
        stop();
        putBack(true);
      }
      if (waiting) {
        return;
      }
      waiting = true;
      setTimeout(function () {
        waiting = false;
        if (view.staged || pressed) {
          return;
        }
        var best = view.here,
          least = Infinity;
        SECTIONS.forEach(function (s) {
          var r = $(s.id).getBoundingClientRect(),
            d = Math.max(r.top - innerHeight / 2, innerHeight / 2 - r.bottom, 0);
          if (d < least || (d === least && s.id === view.here)) {
            least = d;
            best = s.id;
          }
        });
        if (best !== view.here) {
          view.here = best;
          drawShell();
        }
      }, 120);
    },
    { passive: true },
  );

  // ---- The other language is another address: the theme, the look, the form and the window in front go along in it ----
  function otherLanguage(e, a) {
    if (e.ctrlKey || e.shiftKey || e.metaKey || e.button) {
      return;
    }
    e.preventDefault();
    if (a.hasAttribute('aria-current')) {
      return;
    }
    var along = new URLSearchParams({ theme: HX.state.theme, look: view.look, form: view.docked ? 'dock' : 'bar' });
    location.href = a.href + '?' + along + (view.here && view.here !== 'hexway' ? '#' + view.here : '');
  }
  /** What came along, taken off the address once read: a reload, or a link someone copies, is a fresh page. */
  function arrive() {
    var along = new URLSearchParams(location.search);
    if (/^(console|glass)$/.test(along.get('look'))) {
      view.look = along.get('look');
    }
    view.docked = along.get('form') === 'dock';
    if (location.search && location.protocol !== 'file:') {
      history.replaceState(null, '', location.pathname + location.hash);
    }
    return body.dataset.theme;
  }

  var wide = innerWidth,
    drawn = false;
  function drawAll() {
    drawPage();
    drawShell();
  }
  /** A theme is colours, and those are in the style sheet: only the words and the signs that name it are drawn again. */
  function drawTheme() {
    HX.each('#choices .mini', function (m) {
      m.shadowRoot.querySelector('[data-theme]').dataset.theme = HX.state.theme;
    });
    Move.redraw($('hexway').querySelector('.title'), Parts.heading('hexway', $('hexway').classList.contains('min')));
    Move.redraw($('ring-home'), ringOf(0, 0));
    drawShell();
    if (view.pop) {
      POPS[view.pop]();
    }
  }
  addEventListener('DOMContentLoaded', function () {
    HX.init({
      theme: arrive(),
      draw: function () {
        if (drawn) {
          drawTheme();
        } else {
          drawn = true;
          drawAll();
        }
      },
      change: function (apply) {
        Move.fade(apply, 'palette');
      },
      resize: function () {
        if (view.staged) {
          stop();
          putBack();
        }
        if (innerWidth !== wide) {
          wide = innerWidth;
          drawPage();
        }
        drawShell();
      },
    });
  });
  return {
    view: view,
    $: $,
    side: side,
    still: still,
    chip: chip,
    open: open,
    close: close,
    modal: modal,
    focusOn: focusOn,
    keyOf: keyOf,
    safe: safe,
    onWall: onWall,
    type: type,
    drawShell: drawShell,
  };
})();
