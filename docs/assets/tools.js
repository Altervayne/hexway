/*
 * The four modules, working on this page only. Hexpick reads the wallpaper's pixels and the flat colour of a window's parts; Hexspan
 * measures CSS pixels; Hexsnap shows a live copy of the framed area, not an image file; Hexboard lists what was picked, measured, cut
 * out or copied on this page after a yes. It never reads the clipboard, and nothing outlives the page.
 * Keys are the app's: arrows move by 1 (10 with Shift), Enter places and takes, Esc leaves.
 */
(function () {
  var T = HX.T,
    $ = P.$,
    view = P.view,
    t = null,
    board = { on: false, items: [] },
    back = '';

  // ---- Copying: only on the visitor's own click or Enter ----
  function copy(words, kind, swatch) {
    keepItem(kind, words);
    var mark = swatch ? '<i class="swatch" style="background:' + swatch + '"></i>' : '';
    function said(ok) {
      P.chip(
        ok
          ? T('Copied ', 'Copi\u00e9 : ') + words
          : words + T(' (the browser kept it off your clipboard)', " (le navigateur ne l'a pas mis dans le presse-papiers)"),
        view.added.hexboard && board.on
          ? [
              [
                'Hexboard',
                function () {
                  P.open('board');
                },
              ],
            ]
          : [],
        mark,
      );
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(words).then(
        function () {
          said(true);
        },
        function () {
          said(false);
        },
      );
    } else {
      said(false);
    }
  }

  // ---- Reading a colour ----
  var pixels = {};
  /** The wallpaper on a canvas. */
  function load(theme) {
    if (pixels[theme]) {
      return;
    }
    pixels[theme] = { ready: false };
    function put(img) {
      var c = document.createElement('canvas'),
        x = c.getContext('2d', { willReadFrequently: true });
      c.width = img.naturalWidth;
      c.height = img.naturalHeight;
      x.drawImage(img, 0, 0);
      pixels[theme] = { ready: true, w: c.width, h: c.height, data: x.getImageData(0, 0, c.width, c.height).data };
      if (t) {
        draw();
      }
    }
    var full = new Image();
    full.onload = function () {
      put(full);
    };
    full.src = Parts.base + 'assets/wall-' + theme + '.webp';
  }
  function hex(r, g, b) {
    return (
      '#' +
      [r, g, b]
        .map(function (v) {
          return ('0' + v.toString(16)).slice(-2);
        })
        .join('')
        .toUpperCase()
    );
  }
  function wallAt(x, y) {
    var p = pixels[HX.state.theme];
    if (!p || !p.ready) {
      return null;
    }
    var s = Math.max(innerWidth / 1920, innerHeight / 1200),
      u = ((x - innerWidth / 2) / s + 960) / 1920,
      v = ((y - innerHeight / 2) / s + 600) / 1200;
    var i = 4 * (Math.max(0, Math.min(p.h - 1, Math.floor(v * p.h))) * p.w + Math.max(0, Math.min(p.w - 1, Math.floor(u * p.w))));
    return hex(p.data[i], p.data[i + 1], p.data[i + 2]);
  }
  /** What is under the pointer: 'wall', a flat colour, or null where the page cannot tell (pictures, icons, glass). */
  function under(x, y) {
    var list = document.elementsFromPoint(x, y),
      i;
    for (i = 0; i < list.length; i += 1) {
      var el = list[i];
      if (el.closest('#tool')) {
        continue;
      }
      if (el.classList.contains('wall')) {
        return 'wall';
      }
      if (el.closest('svg,img,.ico,.pond,.mini')) {
        return null;
      }
      var css = getComputedStyle(el),
        c = /rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?\)/.exec(css.backgroundColor);
      if (css.backgroundImage !== 'none' || (css.backdropFilter !== 'none' && css.backdropFilter)) {
        return null;
      }
      if (c && c[4] === undefined) {
        return hex(+c[1], +c[2], +c[3]);
      }
      if (c && +c[4] > 0) {
        return null;
      }
    }
    return null;
  }

  // ---- The overlay the three screen tools share ----
  function start(kind) {
    back = P.keyOf(document.activeElement);
    P.close();
    P.chip(null);
    P.modal('');
    var el = document.createElement('div');
    el.id = 'tool';
    el.className = 'hx tool ' + kind;
    el.tabIndex = 0;
    el.setAttribute('role', 'application');
    el.setAttribute(
      'aria-label',
      {
        hexpick: T(
          'Hexpick. Arrows move, Enter copies the colour, Escape leaves.',
          'Hexpick. Les fl\u00e8ches d\u00e9placent, Entr\u00e9e copie la couleur, \u00c9chap quitte.',
        ),
        hexspan: T(
          'Hexspan. Arrows move, Enter sets each end, Escape leaves.',
          'Hexspan. Les fl\u00e8ches d\u00e9placent, Entr\u00e9e pose chaque bout, \u00c9chap quitte.',
        ),
        hexsnap: T(
          'Hexsnap. Arrows move, Enter sets each corner, then captures. Escape leaves.',
          'Hexsnap. Les fl\u00e8ches d\u00e9placent, Entr\u00e9e pose chaque coin, puis capture. \u00c9chap quitte.',
        ),
      }[kind],
    );
    if (kind === 'hexpick') {
      el.classList.add('pick');
      load(HX.state.theme);
    }
    document.body.appendChild(el);
    P.modal('tool');
    t = { kind: kind, el: el, x: Math.round(innerWidth / 2), y: Math.round(innerHeight / 2), from: null, area: null, box: true };
    el.innerHTML = '<div class="draw" role="status"></div><div class="toolbar"></div>';
    bar();
    draw();
    el.focus();
    Move.play(el, [{ opacity: 0 }, { opacity: 1 }], {
      duration: Move.time('instruments-enter'),
      easing: Move.value('decelerate'),
    });
    el.addEventListener('pointermove', function (e) {
      if (e.target.closest('.toolbar') && !t.down) {
        return;
      }
      if (t.area && !t.down) {
        return;
      }
      t.x = e.clientX;
      t.y = e.clientY;
      ask();
    });
    el.addEventListener('pointerdown', function (e) {
      if (e.button || e.target.closest('.toolbar')) {
        return;
      }
      t.x = e.clientX;
      t.y = e.clientY;
      if (kind !== 'hexpick') {
        t.down = true;
        t.from = [t.x, t.y];
        t.area = null;
        el.setPointerCapture(e.pointerId);
        bar();
      }
      draw();
    });
    el.addEventListener('pointerup', function (e) {
      if (kind === 'hexpick') {
        if (!e.button && !e.target.closest('.toolbar')) {
          take();
        }
        return;
      }
      if (t.down) {
        t.down = false;
        if (Math.hypot(t.x - t.from[0], t.y - t.from[1]) < 5) {
          t.from = null;
          draw();
        } else {
          settle();
        }
      }
    });
    el.addEventListener(
      'wheel',
      function (e) {
        e.preventDefault();
      },
      { passive: false },
    );
    el.addEventListener('contextmenu', function (e) {
      e.preventDefault();
      e.stopPropagation();
      end();
    });
    el.addEventListener('dblclick', function (e) {
      if (t.kind === 'hexsnap' && t.area && !e.target.closest('.toolbar')) {
        capture();
      }
    });
    el.addEventListener('click', function (e) {
      var b = e.target.closest('button');
      if (!b) {
        return;
      }
      if (b.dataset.t === 'end') {
        end();
      } else if (b.dataset.t === 'take') {
        capture();
      } else {
        t.box = b.dataset.t === 'box';
        t.from = t.area = null;
        bar();
        draw();
        el.focus();
      }
    });
    el.addEventListener('keydown', keys);
  }
  function end() {
    if (!t) {
      return;
    }
    var el = t.el;
    t = null;
    el.removeAttribute('id');
    el.classList.add('leaving');
    el.inert = true;
    Move.play(
      el,
      [Move.shown(el), { opacity: 0 }],
      { duration: Move.time('instruments-exit'), easing: Move.value('accelerate'), fill: 'forwards' },
      function () {
        el.remove();
      },
    );
    P.modal('');
    P.focusOn(back);
  }
  function keys(e) {
    var step = e.shiftKey ? 10 : 1,
      move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (e.key === 'Escape') {
      e.stopPropagation();
      if (t.area || t.from) {
        t.area = t.from = null;
        bar();
        draw();
      } else {
        end();
      }
      return;
    }
    if (e.key === 'Tab') {
      var all = [t.el].concat(Array.prototype.slice.call(t.el.querySelectorAll('button'))),
        at = all.indexOf(document.activeElement);
      e.preventDefault();
      all[(at + (e.shiftKey ? all.length - 1 : 1)) % all.length].focus();
      return;
    }
    if (e.target !== t.el) {
      return;
    }
    if (move) {
      e.preventDefault();
      if (t.area && t.kind === 'hexsnap') {
        t.area.x = Math.max(0, Math.min(innerWidth - t.area.w, t.area.x + move[0]));
        t.area.y = Math.max(0, Math.min(innerHeight - t.area.h, t.area.y + move[1]));
      } else {
        if (t.area) {
          t.area = t.from = null;
          bar();
        }
        t.x = Math.max(0, Math.min(innerWidth - 1, t.x + move[0]));
        t.y = Math.max(0, Math.min(innerHeight - 1, t.y + move[1]));
      }
      draw();
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (t.kind === 'hexpick') {
        take();
      } else if (t.kind === 'hexsnap' && t.area) {
        capture();
      } else if (t.from && !t.area) {
        settle();
      } else {
        t.from = [t.x, t.y];
        t.area = null;
        draw();
      }
    }
  }
  var frame = 0;
  function ask() {
    if (!frame) {
      frame = requestAnimationFrame(function () {
        frame = 0;
        if (t) {
          draw();
        }
      });
    }
  }
  function rect() {
    return (
      t.area ||
      (t.from && {
        x: Math.min(t.x, t.from[0]),
        y: Math.min(t.y, t.from[1]),
        w: Math.abs(t.x - t.from[0]),
        h: Math.abs(t.y - t.from[1]),
      })
    );
  }
  function measure() {
    var r = rect();
    return t.box
      ? Math.round(r.w) + ' x ' + Math.round(r.h) + ' px'
      : Math.round(Math.hypot(t.x - t.from[0], t.y - t.from[1])) + ' px';
  }
  function draw() {
    var out = '',
      r = rect(),
      i,
      tag = function (x, y, words) {
        return (
          '<span class="tag" style="left:' +
          Math.max(8, Math.min(innerWidth - 190, x)) +
          'px;top:' +
          Math.max(8, Math.min(innerHeight - 40, y)) +
          'px">' +
          words +
          '</span>'
        );
      };
    if (t.kind === 'hexpick') {
      var seen = under(t.x, t.y),
        cells = [];
      if (seen === 'wall') {
        for (i = 0; i < 169; i += 1) {
          cells.push(wallAt(t.x + (i % 13) - 6, t.y + Math.floor(i / 13) - 6) || '#888888');
        }
        t.colour = wallAt(t.x, t.y);
      } else {
        cells = [seen || '#3A3128'];
        t.colour = seen;
      }
      out =
        HX.loupe(t.x, t.y, cells) +
        tag(
          t.x - 48,
          t.y + (t.y > innerHeight - 150 ? -122 : 96),
          t.colour
            ? '<i class="swatch" style="background:' + t.colour + '"></i>' + t.colour
            : T('Not readable here: try the wallpaper', "Illisible ici : essayez le fond d'\u00e9cran"),
        );
    } else {
      if (!r || !t.area) {
        out = '<span class="cross" style="left:' + t.x + 'px;top:' + t.y + 'px"></span>';
      }
      if (r && t.kind === 'hexspan' && !t.box) {
        out +=
          '<span class="ruler" style="left:' +
          t.from[0] +
          'px;top:' +
          (t.from[1] - 1) +
          'px;width:' +
          Math.hypot(t.x - t.from[0], t.y - t.from[1]) +
          'px;rotate:' +
          Math.atan2(t.y - t.from[1], t.x - t.from[0]) +
          'rad"></span>' +
          tag((t.x + t.from[0]) / 2 + 14, (t.y + t.from[1]) / 2 + 14, measure());
      } else if (r) {
        out +=
          '<span class="' +
          (t.kind === 'hexsnap' ? 'dim' : 'span-box') +
          '" style="left:' +
          r.x +
          'px;top:' +
          r.y +
          'px;width:' +
          r.w +
          'px;height:' +
          r.h +
          'px"></span>' +
          tag(
            r.x,
            r.y > 46 ? r.y - 34 : r.y + 8,
            Math.round(r.w) + ' x ' + Math.round(r.h) + (t.kind === 'hexspan' ? ' px' : ''),
          );
      }
    }
    t.el.querySelector('.draw').innerHTML = out;
  }
  function bar() {
    var b = function (id, words, more) {
        return '<button type="button" data-t="' + id + '"' + (more || '') + '>' + words + '</button>';
      },
      hint =
        t.kind === 'hexpick'
          ? T('Click a colour to copy it', 'Cliquez une couleur pour la copier')
          : t.area
            ? t.kind === 'hexsnap'
              ? T('Arrows move it', 'Les fl\u00e8ches la d\u00e9placent')
              : T('Copied. Drag again for another', 'Copi\u00e9. Tracez pour une autre mesure')
            : T('Drag over the page', 'Faites glisser sur la page');
    t.el.querySelector('.toolbar').innerHTML =
      (t.kind === 'hexspan'
        ? b('line', T('Line', 'Ligne'), ' aria-pressed="' + !t.box + '"') +
          b('box', T('Box', 'Cadre'), ' aria-pressed="' + t.box + '"') +
          '<hr>'
        : '') +
      '<small>' +
      hint +
      '</small>' +
      (t.kind === 'hexsnap' && t.area ? b('take', T('Capture', 'Capturer'), ' class="go"') : '') +
      b('end', T('Leave (Esc)', 'Quitter (\u00c9chap)'));
    if (!t.el.contains(document.activeElement)) {
      t.el.focus();
    }
  }
  function take() {
    var c = t.colour;
    if (!c) {
      return;
    }
    end();
    copy(c, 'colour', c);
  }
  function settle() {
    if (t.kind === 'hexspan') {
      var words = measure();
      t.area = t.box ? rect() : { x: 0, y: 0, w: 0, h: 0 };
      bar();
      keepItem('measure', words);
      if (navigator.clipboard) {
        navigator.clipboard.writeText(words).catch(function () {});
      }
      draw();
      return;
    }
    t.area = rect();
    if (t.area.w < 8 || t.area.h < 8) {
      t.area = t.from = null;
    }
    bar();
    draw();
  }

  // ---- Hexsnap's cut-out: a copy of what is on the page now, behind a window the size of the area ----
  function capture() {
    var a = t.area,
      scale = Math.min(1, Math.min(560, innerWidth - 80) / a.w, (innerHeight * 0.5) / a.h),
      size = Math.round(a.w) + ' x ' + Math.round(a.h);
    end();
    keepItem('image', T('Image ', 'Image ') + size);
    $('shot').innerHTML =
      '<h2 id="shot-title">' +
      T('Screenshot, ', 'Capture, ') +
      size +
      '</h2><div id="cut" style="width:' +
      a.w * scale +
      'px;height:' +
      a.h * scale +
      'px"></div><p class="quiet">' +
      T(
        'On your PC this is a picture: on your clipboard, in your Screenshots folder, and open in the editor. Here it stays on the page.',
        "Sur votre PC, c'est une image : dans le presse-papiers, dans votre dossier Captures d'\u00e9cran, et ouverte dans l'\u00e9diteur. Ici, elle reste dans la page.",
      ) +
      '</p><div class="get"><button type="button" class="go small" id="shot-close">' +
      T('Close', 'Fermer') +
      '</button><button type="button" class="plain small" id="shot-again">' +
      T('Another one', 'Une autre') +
      '</button></div>';
    copyPage($('cut'), a, scale);
    $('shot-close').onclick = P.closeShot;
    $('shot-again').onclick = function () {
      start('hexsnap');
      back = '#modules [data-use="hexsnap"]';
    };
    P.modal('shot');
    $('shot-close').focus();
    // The piece cut out goes from where it was to where it is shown.
    var c = $('cut'),
      to = c.getBoundingClientRect();
    if (Move.travels()) {
      $('shot').classList.add('flying');
      Move.play(
        c,
        [
          {
            transform:
              'translate(' +
              (a.x + a.w / 2 - to.left - to.width / 2) +
              'px,' +
              (a.y + a.h / 2 - to.top - to.height / 2) +
              'px) scale(' +
              1 / scale +
              ')',
          },
          { transform: 'none' },
        ],
        { duration: Move.time('window'), easing: Move.value('decelerate') },
        function () {
          $('shot').classList.remove('flying');
        },
      );
    }
  }
  P.closeShot = function () {
    Move.hide($('shot'), 'menu', [0, 0], function () {
      $('shot').innerHTML = '';
    });
    P.modal('');
    P.focusOn(back);
  };
  function copyPage(into, a, scale) {
    var root = into.attachShadow({ mode: 'open' }),
      page = document.createElement('body'),
      stage = document.createElement('div');
    Array.prototype.forEach.call(document.querySelectorAll('link[rel=stylesheet]'), function (l) {
      root.appendChild(l.cloneNode());
    });
    page.className = document.body.className;
    page.dataset.look = view.look;
    page.inert = true;
    page.style.cssText =
      'position:absolute;left:0;top:0;width:' +
      innerWidth +
      'px;height:' +
      innerHeight +
      'px;min-height:0;overflow:hidden;transform-origin:0 0;transform:scale(' +
      scale +
      ') translate(' +
      -a.x +
      'px,' +
      -a.y +
      'px)';
    ['.wall', '#desk', '#dropped', '#crown', '#shell'].forEach(function (s) {
      var from = document.querySelector(s);
      if (!from || s === '#dropped') {
        return;
      }
      var to = from.cloneNode(true);
      if (s === '#desk') {
        to.style.cssText = 'position:absolute;left:0;width:' + innerWidth + 'px;top:' + from.getBoundingClientRect().top + 'px';
      } else if (s === '.wall') {
        to.style.position = 'absolute';
      }
      to.inert = false;
      page.appendChild(to);
    });
    Array.prototype.forEach.call(document.querySelectorAll('body > svg'), function (d) {
      page.appendChild(d.cloneNode(true));
    });
    // A copy leaves out what is sealed inside a preview: it is carried over.
    var minis = document.querySelectorAll('#choices .mini');
    Array.prototype.forEach.call(page.querySelectorAll('#choices .mini'), function (m, i) {
      m.attachShadow({ mode: 'open' }).innerHTML = minis[i].shadowRoot.innerHTML;
    });
    stage.dataset.theme = HX.state.theme;
    stage.appendChild(page);
    root.appendChild(stage);
  }

  // ---- Hexboard ----
  function keepItem(kind, words) {
    if (!view.added.hexboard || !board.on || !words) {
      return;
    }
    board.items = [{ kind: kind, words: words, at: Date.now() }]
      .concat(
        board.items.filter(function (i) {
          return i.words !== words;
        }),
      )
      .slice(0, 30);
    if (view.pop === 'board') {
      P.drawBoard();
    }
  }
  function age(at) {
    var m = Math.floor((Date.now() - at) / 60000);
    return m ? m + ' min' : T('now', "\u00e0 l'instant");
  }
  function row(item, i) {
    return (
      '<li data-key="' +
      P.safe(item.words) +
      '"><button type="button" data-item="' +
      i +
      '">' +
      (item.kind === 'colour'
        ? '<i class="swatch" style="background:' + item.words + '"></i>'
        : Art.glyph({ text: 'page', measure: 'desktop', image: 'screen' }[item.kind], 18)) +
      '<span class="cut">' +
      P.safe(item.words) +
      '</span><small>' +
      age(item.at) +
      '</small></button></li>'
    );
  }
  P.drawBoard = function () {
    if (!board.on) {
      $('board').innerHTML =
        '<div class="say"><p>' +
        T(
          'Hexboard keeps what you copy so you can paste it again. On this page that means what you copy, pick or measure here, until you close the page. It does not read your clipboard.',
          "Hexboard garde ce que vous copiez pour le recoller. Sur cette page : ce que vous y copiez, piochez ou mesurez, jusqu'\u00e0 sa fermeture. Il ne lit pas votre presse-papiers.",
        ) +
        '</p><div class="get" style="margin-top:14px"><button type="button" class="go small" id="keep-yes">' +
        T('Start keeping', 'Commencer') +
        '</button><button type="button" class="plain small" id="keep-no">' +
        T('Not now', 'Plus tard') +
        '</button></div></div>';
      $('keep-yes').onclick = function (e) {
        e.stopPropagation();
        board.on = true;
        P.drawBoard();
        $('find-kept').focus();
      };
      $('keep-no').onclick = function (e) {
        e.stopPropagation();
        P.close(true);
      };
      return;
    }
    if ($('find-kept')) {
      fill($('find-kept').value);
      return;
    }
    $('board').innerHTML =
      '<label class="search">' +
      Art.glyph('search', 16) +
      '<input id="find-kept" autocomplete="off" spellcheck="false" placeholder="' +
      T('Search what you copied here', 'Rechercher dans ce que vous avez copi\u00e9 ici') +
      '" aria-label="' +
      T('Search what you copied here', 'Rechercher dans ce que vous avez copi\u00e9 ici') +
      '"></label><div id="kept"></div>';
    fill('');
  };
  /** While someone types, rows come and go at once: the board stands on the bar, and a shrinking list would leave them hanging above it. */
  function fill(q, typing) {
    var found = board.items.map(row).filter(function (_, i) {
      return board.items[i].words.toLowerCase().indexOf(q.toLowerCase()) >= 0;
    });
    var markup = found.length
      ? '<ul class="list">' + found.join('') + '</ul>'
      : '<p class="say">' +
        (board.items.length
          ? T('Nothing matches.', 'Aucun r\u00e9sultat.')
          : T(
              'Nothing here yet. Copy a line of this page and it will show up.',
              "Rien pour l'instant. Copiez une ligne de cette page et elle appara\u00eetra ici.",
            )) +
        '</p>';
    function change() {
      Move.redraw($('kept'), markup);
    }
    if (typing) {
      change();
    } else {
      Move.glide($('kept'), 'li', change);
    }
  }
  $('board').addEventListener('input', function (e) {
    if (e.target.id === 'find-kept') {
      fill(e.target.value, true);
    }
  });
  $('board').addEventListener('click', function (e) {
    var b = e.target.closest('[data-item]');
    if (!b) {
      return;
    }
    e.stopPropagation();
    var item = board.items[+b.dataset.item];
    P.close(true);
    if (item.kind === 'image') {
      P.chip(T('The picture itself is not kept on this page.', "L'image elle-m\u00eame n'est pas gard\u00e9e sur cette page."));
      return;
    }
    (navigator.clipboard ? navigator.clipboard.writeText(item.words) : Promise.reject()).then(
      function () {
        P.chip(T('Copied. Press Ctrl+V.', 'Copi\u00e9. Appuyez sur Ctrl+V.'));
      },
      function () {
        P.chip(item.words);
      },
    );
  });
  // The page is told that something was copied, and takes the words that were selected, not the clipboard.
  document.addEventListener('copy', function () {
    if (!view.added.hexboard || !board.on) {
      return;
    }
    var f = document.activeElement,
      words =
        f && f.selectionStart !== undefined && f.value ? f.value.slice(f.selectionStart, f.selectionEnd) : String(getSelection());
    words = words.replace(/\s+/g, ' ').trim().slice(0, 400);
    if (words) {
      keepItem('text', words);
      P.chip(T('Hexboard kept what you copied.', 'Hexboard a gard\u00e9 ce que vous avez copi\u00e9.'), [
        [
          T('Open Hexboard', 'Ouvrir Hexboard'),
          function () {
            P.open('board');
          },
        ],
      ]);
    }
  });

  P.use = function (id) {
    if (id === 'hexboard') {
      P.open('board');
    } else {
      start(id);
    }
  };
  P.drop = function (id) {
    if (id === 'hexboard') {
      board = { on: false, items: [] };
    }
  };
  P.forget = function () {
    P.drop('hexboard');
  };
})();
