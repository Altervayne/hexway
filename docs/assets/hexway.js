/*
 * Hexway's surfaces as markup: the bar, the dock, the top bar, Start, the ring and the loupe. Also the page's theme and language, and
 * what a phone offers in place of a working bar. Measures and colours: hexway.css.
 */
var HX = (function () {
  var state = { lang: document.documentElement.lang === 'fr' ? 'fr' : 'en', theme: 'dark' };
  /** French sets a space before : ; ? ! and %, and inside its quotes; it must not break there. */
  function tie(fr) {
    return typeof fr === 'string' ? fr.replace(/ ([:;?!%\u00bb])/g, '\u00a0$1').replace(/\u00ab /g, '\u00ab\u00a0') : fr;
  }
  function T(en, fr) {
    return state.lang === 'fr' ? tie(fr) : en;
  }
  function each(selector, run, root) {
    Array.prototype.forEach.call((root || document).querySelectorAll(selector), run);
  }

  // ---- Glyphs drawn for this page and the ring, in the set's hand: 20 units, 24 for the ring's ----
  var G24 = {
    capture: 'M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 12h6M12 9v6',
    region: 'M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4',
    text: 'M5 6h14M12 6v13M9 19h6',
    video: 'M3 6h12v12H3zM15 10l6-3v10l-6-3',
    routine: 'M4 6h4M4 12h4M4 18h4M12 6h8M12 12h8M12 18h8',
    lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
    hive: 'M8 3.500l4 2.3v4.6L8 12.500l-4-2.1V5.800zM16 3.500l4 2.3v4.6L16 12.500l-4-2.1V5.800zM12 11.500l4 2.3v4.6L12 20l-4-2.1v-4.6z',
    terminal: 'M3 5h18v14H3zM7 10l3 2.5L7 15M12 15h5',
    pick: 'M14 6l4 4M16 4l4 4-9.5 9.5L6 19l1.5-4.5zM4 21h6',
    folder: 'M3 6h6l2 2h10v11H3z',
    language:
      'M12 3.500a8.500 8.500 0 1 0 0 17a8.500 8.500 0 0 0 0-17M3.500 12h17M12 3.500c-5 5-5 12 0 17M12 3.500c5 5 5 12 0 17',
    contrast: 'M12 3.500a8.500 8.500 0 1 0 0 17a8.500 8.500 0 0 0 0-17M12 3.500v17M15 8h4M15 12h5.500M15 16h4',
    dock: 'M3 4h18v13H3zM7 14h10M6 20h12',
    code: 'M8 7l-5 5 5 5M16 7l5 5-5 5',
    ring: 'M12 3l2.600 1.500v3L12 9L9.400 7.500v-3zM12 15l2.600 1.500v3L12 21l-2.600-1.500v-3zM5.500 9l2.600 1.500v3L5.500 15l-2.600-1.500v-3zM18.500 9l2.600 1.500v3L18.500 15l-2.600-1.500v-3z',
    history: 'M4 12a8 8 0 1 0 2.500-5.800M4 4v4h4M12 8v4l3 2',
    person: 'M12 5a3.500 3.500 0 1 0 0 7a3.500 3.500 0 0 0 0-7M5.500 20a6.500 6.500 0 0 1 13 0',
    back: 'M10 6l-6 6 6 6M4 12h16',
    down: 'M12 4v11M7 11l5 5 5-5M5 20h14',
  };
  function g24(name, size) {
    return (
      '<svg class="glyph" width="' +
      size +
      '" height="' +
      size +
      '" viewBox="0 0 24 24" aria-hidden="true" style="stroke-width:' +
      (1.4 * 24) / size +
      '"><path d="' +
      G24[name] +
      '"/></svg>'
    );
  }

  // ---- A number or a letter in a shape: centred by what is drawn, not by its line box ----
  var ruler = document.createElement('canvas').getContext('2d');
  function inked(text, width, height, size) {
    ruler.font = '600 ' + size * 10 + 'px "Segoe UI Variable Text", "Segoe UI", sans-serif';
    var m = ruler.measureText(text),
      x = width / 2 - (m.actualBoundingBoxRight - m.actualBoundingBoxLeft) / 20,
      y = height / 2 + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 20;
    return (
      '<svg class="inked" viewBox="0 0 ' +
      width +
      ' ' +
      height +
      '"><text x="' +
      x.toFixed(2) +
      '" y="' +
      y.toFixed(2) +
      '" font-size="' +
      size +
      '">' +
      text +
      '</text></svg>'
    );
  }

  // ---- Apps ----
  var NAMES = {
    files: ['Files', 'Fichiers'],
    browser: ['Browser', 'Navigateur'],
    code: ['Code', 'Code'],
    terminal: ['Terminal', 'Terminal'],
    chat: ['Chat', 'Messages'],
    mail: ['Mail', 'Courrier'],
    notes: ['Notes', 'Notes'],
    music: ['Music', 'Musique'],
    photos: ['Photos', 'Photos'],
    sheets: ['Sheets', 'Tableur'],
    calculator: ['Calculator', 'Calculatrice'],
    settings: ['Hexway settings', 'Param\u00e8tres Hexway'],
    maps: ['Maps', 'Cartes'],
    reader: ['Reader', 'Lecture'],
    planner: ['Planner', 'Agenda'],
    clips: ['Clips', 'Vid\u00e9os'],
    arcade: ['Arcade', 'Arcade'],
  };
  function name(id) {
    return NAMES[id] ? T(NAMES[id][0], NAMES[id][1]) : id;
  }
  function box(id, size) {
    return (
      '<span class="box"' + (size ? ' style="width:' + size + 'px;height:' + size + 'px"' : '') + '>' + Art.icon(id) + '</span>'
    );
  }
  /** A page section's own icon: a glyph on a coloured tile, like any app's. */
  function mine(inner, from, to, size) {
    return (
      '<span class="box"' +
      (size ? ' style="width:' + size + 'px;height:' + size + 'px"' : '') +
      '><span class="ico mine" style="color:#FFF;background:linear-gradient(180deg,' +
      from +
      ',' +
      to +
      ')">' +
      inner +
      '</span></span>'
    );
  }
  function marks(count, here) {
    return here
      ? '<span class="run on"><i></i></span>'
      : count
        ? '<span class="run' + (count > 1 ? ' many' : '') + '">' + '<i></i>'.repeat(Math.min(count, 3)) + '</span>'
        : '';
  }

  // ---- The clock: the visitor's own time where the bar is live, a fixed one in pictures ----
  function clockWords(look, date) {
    var two = function (n) {
        return ('0' + n).slice(-2);
      },
      locale = state.lang === 'fr' ? 'fr-FR' : 'en-GB';
    var day = date.toLocaleDateString(locale, { weekday: 'short' }).replace('.', ''),
      month = date.toLocaleDateString(locale, { month: 'short' }).replace('.', '');
    if (look === 'console') {
      return [
        two(date.getHours()) + ':' + two(date.getMinutes()) + ':' + two(date.getSeconds()),
        day.toUpperCase() + ' ' + two(date.getDate()) + (state.lang === 'fr' ? '/' : '.') + two(date.getMonth() + 1),
      ];
    }
    return [
      two(date.getHours()) + ':' + two(date.getMinutes()),
      day.charAt(0).toUpperCase() + day.slice(1) + ' ' + date.getDate() + ' ' + month,
    ];
  }
  var PICTURE_TIME = new Date(2026, 11, 26, 14, 36, 8);
  function clock(look, live) {
    var words = clockWords(look, live ? new Date() : PICTURE_TIME);
    return (
      '<b' + (live ? ' data-time' : '') + '>' + words[0] + '</b><span' + (live ? ' data-date' : '') + '>' + words[1] + '</span>'
    );
  }

  // ---- The bar ----
  function meter(label, value) {
    return (
      '<span class="meter' +
      (value > 85 ? ' hot' : '') +
      '" style="--v:' +
      value +
      '%"><b>' +
      label +
      '</b><em>' +
      value +
      '%</em><i></i></span>'
    );
  }
  function status() {
    return Art.glyph('wifi', 18) + Art.glyph('volume', 18) + Art.glyph('battery', 18);
  }
  function task(app) {
    var tag = app.attrs ? 'button' : 'span';
    return (
      '<' +
      tag +
      ' class="task' +
      (app.here ? ' here' : '') +
      (app.named ? ' named' : '') +
      '" ' +
      (app.attrs || '') +
      '>' +
      (app.icon || box(app.id)) +
      (app.named ? '<span class="cut">' + app.named + '</span>' : '') +
      (app.tab ? '<i class="tab" style="background:' + app.tab + '"></i>' : '') +
      marks(app.marks, app.here) +
      '</' +
      tag +
      '>'
    );
  }
  /** o: look, field, open, apps, hives (markup at the head of the windows), prefs (markup beside the clock), meters, tray,
      live (attribute strings for start, status, clock). */
  function bar(o) {
    var live = o.live || {},
      tag = o.live ? 'button' : 'span';
    var start =
      '<' +
      tag +
      ' class="start' +
      (o.field ? ' field' : '') +
      (o.open ? ' open' : '') +
      '" ' +
      (live.start || '') +
      '>' +
      Art.logo(24) +
      (o.field ? '<span class="hint">' + T('Search', 'Rechercher') + '</span>' : '') +
      '</' +
      tag +
      '>';
    return (
      '<div class="hx-bar">' +
      '<div class="side"><div class="group frame">' +
      start +
      '</div><div class="group frame">' +
      (o.hives || '') +
      o.apps.map(task).join('') +
      '</div></div>' +
      '<div class="side end">' +
      (o.meters
        ? '<div class="group frame meters-group"><span class="meters">' + meter('CPU', 23) + meter('RAM', 61) + '</span></div>'
        : '') +
      (o.tray
        ? '<div class="group frame tray-group"><span class="cell">' +
          Art.glyph('up', 14) +
          '</span><span class="cell">' +
          Art.glyph('cloud', 16) +
          '</span><span class="cell">' +
          Art.glyph('shield', 16) +
          '</span></div>'
        : '') +
      (o.prefs ? '<div class="group frame prefs-group">' + o.prefs + '</div>' : '') +
      '<div class="group frame end-group"><' +
      tag +
      ' class="cell status" ' +
      (live.status || '') +
      '>' +
      status() +
      '</' +
      tag +
      '><' +
      tag +
      ' class="clock" ' +
      (live.clock || '') +
      '>' +
      clock(o.look, !!o.live) +
      '</' +
      tag +
      '>' +
      (o.bell
        ? '<span class="cell bell">' + g24('history', 18) + '</span><span class="cell bell">' + Art.glyph('bell', 18) + '</span>'
        : '') +
      '</div></div></div>'
    );
  }

  // ---- The dock: rests on 56 cells and grows under the pointer, src/ui/bar/dock/magnify.rs ----
  var REACH = 150,
    GROWN = 72;
  function spread(d) {
    d = Math.min(Math.abs(d), REACH);
    return 0.5 * (d + (REACH / Math.PI) * Math.sin((Math.PI * d) / REACH));
  }
  function dockLayout(items, icon, at, strength) {
    var cell = icon + 8,
      x = 5,
      edges = [];
    items.forEach(function (it) {
      var w = it === '|' ? 17 : cell;
      edges.push([x, x + w]);
      x += w;
    });
    var width = x + 5,
      most = (GROWN / icon - 1) * (strength === undefined ? 1 : strength);
    function moved(p) {
      return at === null ? p : p + Math.sign(p - at) * spread(p - at) * most;
    }
    return {
      width: width,
      left: moved(0),
      right: moved(width),
      seats: edges.map(function (e) {
        var a = moved(e[0]),
          b = moved(e[1]),
          middle = (e[0] + e[1]) / 2,
          d = at === null ? REACH : Math.min(REACH, Math.abs(middle - at));
        return { x: a, w: b - a, icon: icon * (1 + most * 0.5 * (1 + Math.cos((Math.PI * d) / REACH))) };
      }),
    };
  }
  function placeDock(row, at, strength) {
    var items = row.dockItems,
      icon = row.dockIcon,
      layout = dockLayout(items, icon, at, strength),
      body = row.querySelector('.body');
    // On whole pixels: an odd row in an even screen, or the reverse, would stand on halves and blur.
    row.style.width = layout.width + 'px';
    row.style.marginLeft = row.parentNode && (row.parentNode.clientWidth - Math.round(layout.width)) % 2 ? '1px' : '';
    body.style.left = layout.left + 'px';
    body.style.right = layout.width - layout.right + 'px';
    var seats = row.querySelectorAll('[data-seat]');
    layout.seats.forEach(function (s, i) {
      var el = seats[i];
      if (items[i] === '|') {
        el.style.left = s.x + s.w / 2 + 'px';
        return;
      }
      el.style.left = s.x + 'px';
      el.style.width = s.w + 'px';
      el.style.height = s.icon + 14 + 'px';
      var face = el.querySelector('.face');
      face.style.width = face.style.height = s.icon + 'px';
      face.style.marginLeft = -s.icon / 2 + 'px';
    });
  }
  /** items: apps as for the bar, start as { id: 'start' }, '|' for a separator. Call wireDocks after it is on the page. */
  function dock(o) {
    var key = 'd' + (dock.count = (dock.count || 0) + 1);
    dock.items = {};
    dock.items[key] = o;
    return (
      '<div class="hx-dock' +
      (o.icon && o.icon < 44 ? ' small' : '') +
      '"><div class="row" data-dock="' +
      key +
      '"><span class="body"></span>' +
      o.items
        .map(function (it) {
          if (it === '|') {
            return '<span class="gap" data-seat></span>';
          }
          var tag = it.attrs ? 'button' : 'span';
          return (
            '<' +
            tag +
            ' class="seat' +
            (it.open ? ' open' : '') +
            '" data-seat ' +
            (it.attrs || '') +
            '><span class="face">' +
            (it.icon ? it.icon.replace('class="box"', 'class="box" style="width:100%;height:100%"') : Art.icon(it.id)) +
            '</span>' +
            marks(it.marks, it.here) +
            (it.tip ? '<span class="tip">' + it.tip + '</span>' : '') +
            '</' +
            tag +
            '>'
          );
        })
        .join('') +
      '</div></div>'
    );
  }
  function wireDocks(root) {
    each(
      '[data-dock]',
      function (row) {
        var o = dock.items[row.dataset.dock],
          still = matchMedia('(prefers-reduced-motion: reduce)').matches,
          strength = 0,
          goal = 0,
          at = 0,
          frame = 0,
          last = 0;
        row.dockItems = o.items;
        row.dockIcon = o.icon || 48;
        // A dock drawn again keeps its growth.
        if (row.again) {
          row.again();
          return;
        }
        placeDock(row, o.at === undefined ? null : o.at);
        if (!o.magnify) {
          return;
        }
        var GROWTH = Move.time('growth');
        function step(now) {
          frame = 0;
          strength += Math.sign(goal - strength) * Math.min(Math.abs(goal - strength), (last ? now - last : 16) / GROWTH);
          last = now;
          row.again();
          if (strength !== goal) {
            frame = requestAnimationFrame(step);
          } else {
            last = 0;
          }
        }
        function run() {
          if (!frame) {
            frame = requestAnimationFrame(step);
          }
        }
        row.again = function () {
          placeDock(row, strength ? at : null, strength * strength * (3 - 2 * strength));
        };
        if (still) {
          return;
        }
        row.parentNode.addEventListener('pointermove', function (e) {
          if (e.pointerType === 'touch') {
            return;
          }
          at = e.clientX - row.getBoundingClientRect().left;
          goal = 1;
          run();
        });
        row.addEventListener('pointerleave', function () {
          goal = 0;
          run();
        });
      },
      root,
    );
  }

  /** o: name, menus, count (files on the shelf), prefs, live (attribute strings for status, notch), brief. */
  function topBar(o) {
    var live = o.live || {},
      tag = o.live ? 'button' : 'span',
      words = clockWords('premium', o.live ? new Date() : PICTURE_TIME);
    return (
      '<div class="hx-top"><span class="glass"></span>' +
      '<span class="line a"></span><span class="line b"></span><' +
      (live.notch ? 'button' : 'span') +
      ' class="notch" ' +
      (live.notch || '') +
      '><span class="drop"></span><svg class="edge" width="176" height="42"><path d="M0 31.500H6C14 31.500 14 38.500 24 38.500H152C162 38.500 162 31.500 170 31.500H176"/></svg><span class="hexcount"><svg viewBox="0 0 26 23"><path d="M1 11.500L7 1.200H19L25 11.500L19 21.800H7Z"/></svg>' +
      (o.count ? inked(o.count, 26, 23, 12) : '') +
      '</span></' +
      (live.notch ? 'button' : 'span') +
      '>' +
      '<div class="side">' +
      '<span class="item name">' +
      o.name +
      '</span>' +
      (o.menus || [])
        .map(function (m) {
          return '<span class="item">' + m + '</span>';
        })
        .join('') +
      '</div>' +
      '<div class="side">' +
      (o.brief
        ? ''
        : '<span class="meters">' +
          meter('CPU', 23) +
          meter('RAM', 61) +
          '</span><i class="rule"></i><span class="item">' +
          Art.glyph('down', 14) +
          Art.glyph('cloud', 16) +
          '</span><i class="rule"></i>') +
      '<' +
      tag +
      ' class="item" ' +
      (live.status || '') +
      '>' +
      Art.glyph('wifi', 16) +
      Art.glyph('volume', 16) +
      Art.glyph('battery', 16) +
      '</' +
      tag +
      '>' +
      (o.brief ? '' : '<span class="item">' + g24('history', 16) + Art.glyph('bell', 16) + '</span>') +
      (o.prefs || '') +
      '<span class="item">' +
      (o.brief ? '' : '<span' + (o.live ? ' data-date' : '') + '>' + words[1] + '</span>') +
      '<b' +
      (o.live ? ' data-time' : '') +
      '>' +
      words[0] +
      '</b></span></div></div>'
    );
  }

  // ---- Start ----
  function tile(t) {
    var tag = t.href ? 'a' : t.attrs ? 'button' : 'span';
    if (t.label) {
      return (
        '<span class="label" style="grid-column:' +
        (t.at[0] + 1) +
        ' / span 4;grid-row:' +
        (t.at[1] + 1) +
        '">' +
        t.label +
        '</span>'
      );
    }
    return (
      '<' +
      tag +
      ' class="tile' +
      (t.wide ? ' wide' : t.large ? ' large' : '') +
      '" ' +
      (t.at
        ? 'style="grid-area:' +
          (t.at[1] + 1) +
          ' / ' +
          (t.at[0] + 1) +
          ' / span ' +
          (t.large ? 4 : 2) +
          ' / span ' +
          (t.large || t.wide ? 4 : 2) +
          '" '
        : '') +
      (t.href ? 'href="' + t.href + '" ' : '') +
      (t.attrs || '') +
      '>' +
      (t.icon || (t.large ? box(t.id) : box(t.id, 36))) +
      '<span class="cut">' +
      (t.name || name(t.id)) +
      (t.note ? '<small>' + t.note + '</small>' : '') +
      '</span></' +
      tag +
      '>'
    );
  }
  function entry(e) {
    if (e === '|') {
      return '<div class="rule"></div>';
    }
    var tag = e.href ? 'a' : e.attrs ? 'button' : 'div';
    return (
      '<' +
      tag +
      ' class="entry" ' +
      (e.href ? 'href="' + e.href + '" ' : '') +
      (e.attrs || '') +
      '>' +
      Art.glyph(e.glyph, 18) +
      '<span class="cut">' +
      e.name +
      '</span></' +
      tag +
      '>'
    );
  }
  function start(o) {
    return (
      '<div class="hx-start pop ticks" ' +
      (o.attrs || '') +
      '><div class="main"><div class="find">' +
      Art.glyph('search', 18) +
      (o.input
        ? '<input type="text" ' + o.input + '>'
        : '<span>' + (o.query || T('Search apps and actions', 'Rechercher des applications et des actions')) + '</span>') +
      '</div>' +
      '<div class="body"><div class="head"><span>' +
      (o.page || T('Home', 'Accueil')) +
      '</span><hr>' +
      (o.all
        ? '<span>' + o.all + '</span>'
        : Art.glyph('pencil', 14) + '<span>' + T('All apps', 'Toutes les applications') + '</span>' + Art.glyph('right', 12)) +
      '</div><div class="tiles"' +
      (o.rows ? ' style="grid-template-rows:repeat(' + o.rows + ',40px)"' : '') +
      '>' +
      o.tiles.map(tile).join('') +
      '</div></div></div>' +
      '<div class="panel"><div class="person"><span class="face">' +
      g24('person', 18) +
      '</span>' +
      (o.person || 'Mara Lindqvist') +
      '</div>' +
      o.side.map(entry).join('') +
      '<div class="foot">' +
      (o.foot || Art.glyph('nut', 18) + Art.glyph('power', 18)) +
      '</div></div></div>'
    );
  }
  /** Start as a person would have it: two named groups, tiles of three sizes, a gap left where they left it. */
  function plainStart(rows) {
    return start({
      rows: rows,
      tiles: [
        { label: T('Everyday', 'Tous les jours'), at: [0, 0] },
        { id: 'notes', large: true, at: [0, 1] },
        { id: 'photos', wide: true, note: T('From last week', 'De la semaine'), at: [4, 1] },
        { id: 'calculator', at: [8, 1] },
        { id: 'planner', at: [10, 1] },
        { id: 'mail', at: [4, 3] },
        { id: 'terminal', at: [6, 3] },
        { id: 'music', wide: true, note: 'Low Tide Radio', at: [8, 3] },
        { label: T('Moving house', 'D\u00e9m\u00e9nagement'), at: [0, 5] },
        { id: 'files', wide: true, name: T('Quotes', 'Devis'), note: T('Folder', 'Dossier'), at: [0, 6] },
        { id: 'sheets', at: [4, 6] },
        { id: 'maps', at: [6, 6] },
        { id: 'settings', at: [10, 6] },
      ],
      side: [
        { glyph: 'folder', name: T('Personal folder', 'Dossier personnel') },
        { glyph: 'download', name: T('Downloads', 'T\u00e9l\u00e9chargements') },
        { glyph: 'pc', name: T('This PC', 'Ce PC') },
        { glyph: 'folder', name: T('File Explorer', 'Explorateur de fichiers') },
        '|',
        { glyph: 'sliders', name: T('Control Panel', 'Panneau de configuration') },
        { glyph: 'run', name: T('Run...', 'Ex\u00e9cuter...') },
        { glyph: 'nut', name: T('Windows Settings', 'Param\u00e8tres Windows') },
      ],
    });
  }

  // ---- The quick ring ----
  function hexPath(radius, flat, console) {
    var points = [],
      out = '',
      cx = radius * (flat ? 1 : 0.8776),
      cy = radius * (flat ? 0.8824 : 1),
      k = console ? 6 : 10;
    for (var i = 0; i < 6; i += 1) {
      var a = ((i * 60 + (flat ? 90 : 0)) * Math.PI) / 180,
        r = radius - 0.8;
      points.push([cx + r * Math.sin(a), cy - r * Math.cos(a)]);
    }
    points.forEach(function (p, i) {
      function toward(q) {
        var l = Math.hypot(q[0] - p[0], q[1] - p[1]);
        return (p[0] + ((q[0] - p[0]) / l) * k).toFixed(1) + ' ' + (p[1] + ((q[1] - p[1]) / l) * k).toFixed(1);
      }
      var a = toward(points[(i + 5) % 6]),
        b = toward(points[(i + 1) % 6]);
      out += (i ? 'L' : 'M') + a + (console ? 'L' + b : 'Q' + p[0].toFixed(1) + ' ' + p[1].toFixed(1) + ' ' + b);
    });
    return out + 'Z';
  }
  /** o: items [{ name, glyph | icon, attrs }], x, y, aim, look, id. */
  function ring(o) {
    var cut = o.look === 'console',
      cell = hexPath(49, false, cut),
      hub = hexPath(34, true, cut),
      n = o.items.length;
    return (
      '<div class="hx-ring" style="left:' +
      o.x +
      'px;top:' +
      o.y +
      'px" ' +
      (o.attrs || '') +
      '><span class="hub"><svg class="shape" viewBox="0 0 68 60"><path d="' +
      hub +
      '"/></svg>' +
      (o.hub || '') +
      '</span>' +
      o.items
        .map(function (it, i) {
          var a = (i * 2 * Math.PI) / n,
            r = n > 6 ? 108 : 94,
            tag = it.attrs ? 'button' : 'span';
          return (
            '<' +
            tag +
            ' class="hexcell' +
            (o.aim === i ? ' aimed' : '') +
            '" ' +
            (it.attrs || '') +
            ' style="--ux:' +
            Math.sin(a).toFixed(2) +
            ';--uy:' +
            (-Math.cos(a)).toFixed(2) +
            ';left:' +
            Math.round(Math.sin(a) * r) +
            'px;top:' +
            Math.round(-Math.cos(a) * r) +
            'px"><svg class="shape" viewBox="0 0 86 98"><path d="' +
            cell +
            '"/></svg>' +
            (it.icon || g24(it.glyph, 20)) +
            '<span>' +
            it.name +
            '</span></' +
            tag +
            '>'
          );
        })
        .join('') +
      '</div>'
    );
  }
  function plainRing(look, x, y, aim) {
    return ring({
      x: x,
      y: y,
      aim: aim,
      look: look,
      items: [
        { name: T('Capture', 'Capturer'), glyph: 'capture' },
        { name: name('browser'), icon: box('browser', 20) },
        { name: T('Morning setup', 'Matin'), glyph: 'routine' },
        { name: T('Move', 'D\u00e9m\u00e9nager'), glyph: 'hive' },
        { name: T('Lock', 'Verrouiller'), glyph: 'lock' },
        { name: 'Terminal', glyph: 'terminal' },
        { name: T('Pick colour', 'Pipette'), glyph: 'pick' },
        { name: T('Quotes folder', 'Dossier devis'), glyph: 'folder' },
      ],
    });
  }

  // ---- Hexpick's loupe: 13 by 13 pixels around the pointer, the one in the middle framed ----
  /** colours: 169 CSS colours, or one for a flat surface. */
  function loupe(x, y, colours) {
    var cells = '',
      i;
    if (colours.length === 1) {
      cells = '<rect y="-7" width="182" height="182" fill="' + colours[0] + '"/>';
    } else {
      for (i = 0; i < 169; i += 1) {
        cells +=
          '<rect x="' +
          (i % 13) * 14 +
          '" y="' +
          Math.floor(i / 13) * 14 +
          '" width="14.500" height="14.500" fill="' +
          colours[i] +
          '"/>';
      }
    }
    return (
      '<svg class="loupe" style="left:' +
      (x - 95) +
      'px;top:' +
      (y - 84) +
      'px" width="190" height="168" viewBox="0 0 190 168"><defs><clipPath id="loupe"><path d="M48 3H142L187 84L142 165H48L3 84Z"/></clipPath></defs><g clip-path="url(#loupe)"><g transform="translate(4 -7)">' +
      cells +
      '</g><path d="' +
      Array.apply(null, Array(14))
        .map(function (_, k) {
          return 'M' + (4 + k * 14) + ' 0V168M0 ' + (k * 14 - 7) + 'H190';
        })
        .join('') +
      '" stroke="#15120E" stroke-opacity=".3"/></g><path d="M48 3H142L187 84L142 165H48L3 84Z" fill="none" stroke="#15120E" stroke-width="6"/><path d="M48 3H142L187 84L142 165H48L3 84Z" fill="none" stroke="#F28C28" stroke-width="2.500"/><rect x="88" y="77" width="14" height="14" fill="none" stroke="#FFF" stroke-width="2"/></svg>'
    );
  }

  // ---- Theme and language ----
  var page = {};
  function draw() {
    document.body.dataset.theme = state.theme;
    document.documentElement.style.colorScheme = state.theme;
    each('[data-set-theme]', function (b) {
      b.setAttribute('aria-pressed', String(b.dataset.setTheme === state.theme));
    });
    page.draw();
  }
  function setTheme(theme) {
    page.change(function () {
      state.theme = theme;
      draw();
    });
  }
  /** options: theme, draw() after a theme, change(apply) around one, resize(). */
  function init(options) {
    page = options;
    state.theme = options.theme;
    draw();
    addEventListener('resize', page.resize);
    document.addEventListener('click', function (e) {
      var b = e.target.closest('[data-set-theme]');
      if (b) {
        setTheme(b.dataset.setTheme);
      }
      var send = e.target.closest('[data-send]');
      if (send) {
        sendHere(send);
      }
    });
    setInterval(function () {
      var now = new Date();
      each('[data-time]', function (el) {
        var look = el.closest('[data-look]').dataset.look;
        el.textContent = clockWords(el.closest('.hx-top') ? 'premium' : look, now)[0];
      });
    }, 1000);
  }

  /** On a phone the useful step is to get the page onto the PC: the phone's own share sheet, or the address copied. */
  function sendHere(button) {
    var said = button.parentNode.querySelector('[role=status]');
    function say(words) {
      said.textContent = words;
    }
    if (navigator.share) {
      navigator.share({ title: document.title, url: location.href }).catch(function () {});
      return;
    }
    if (navigator.clipboard) {
      navigator.clipboard.writeText(location.href).then(
        function () {
          say(T('Address copied. Open it on your PC.', 'Adresse copi\u00e9e. Ouvrez-la sur votre PC.'));
        },
        function () {
          say(location.href);
        },
      );
      return;
    }
    say(location.href);
  }

  return {
    state: state,
    T: T,
    each: each,
    setTheme: setTheme,
    init: init,
    inked: inked,
    box: box,
    mine: mine,
    bar: bar,
    dock: dock,
    wireDocks: wireDocks,
    topBar: topBar,
    start: start,
    plainStart: plainStart,
    ring: ring,
    plainRing: plainRing,
    loupe: loupe,
    g24: g24,
    status: status,
    clock: clock,
    task: task,
  };
})();
