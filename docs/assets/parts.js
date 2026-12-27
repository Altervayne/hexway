/*
 * What the page lists: its windows, the four modules, the routine's steps and the screenshots, as markup. The page draws these,
 * and scripts/site/build.js writes the same markup into the HTML, so that everything reads without script and nothing moves
 * when the scripts arrive.
 */
var Parts = (function () {
  var T = HX.T;
  /** Where the site's folder is, seen from this page. */
  var base = document.documentElement.dataset.base || '';
  function word(pair) {
    return T(pair[0], pair[1]);
  }
  function glyph(name) {
    return Art.glyph(name, 20, 1.6);
  }

  // ---- The page's windows, as the apps on the bar ----
  function tile(glyphOf, from, to) {
    return function (size) {
      return HX.mine(glyphOf(), from, to, size);
    };
  }
  function plain(name) {
    return function () {
      return glyph(name);
    };
  }
  function drawn(name) {
    return function () {
      return HX.g24(name, 24);
    };
  }
  /** A logo on a neutral plate. */
  function plate(logo, size) {
    var style = size ? ' style="width:' + size + 'px;height:' + size + 'px"' : '';
    return '<span class="box"' + style + '><span class="ico neutral mine">' + logo + '</span></span>';
  }
  var SECTIONS = [
    {
      id: 'hexway',
      name: ['Hexway', 'Hexway'],
      icon: function (size) {
        return plate(Art.logo(48), size);
      },
    },
    {
      id: 'looks',
      name: ['Looks', 'Apparence'],
      note: ['Premium, Console, Glass', 'Premium, Console, Verre'],
      icon: tile(plain('sliders'), '#5E9BD6', '#2A5C9C'),
    },
    { id: 'start', name: ['Start', 'D\u00e9marrer'], icon: tile(plain('apps'), '#E0803A', '#A8480F') },
    {
      id: 'ring',
      name: ['Quick ring', 'Anneau rapide'],
      note: ['Around the pointer', 'Autour du pointeur'],
      icon: tile(drawn('ring'), '#D8604A', '#8E2F20'),
    },
    {
      id: 'groups',
      name: ['Together', 'Ensemble'],
      note: ['Hives and routines', 'Ruches et routines'],
      icon: tile(drawn('hive'), '#8B78D8', '#4F3BA0'),
    },
    { id: 'dock', name: ['Dock', 'Dock'], icon: tile(drawn('dock'), '#46B0A0', '#17685F') },
    {
      id: 'modules',
      name: ['Modules', 'Modules'],
      note: ['Four, each a choice', 'Quatre, chacun un choix'],
      icon: tile(plain('honeycomb'), '#D9A53A', '#96650F'),
    },
    {
      id: 'real',
      name: ['Screenshots', 'Captures'],
      icon: function (size) {
        return HX.box('photos', size);
      },
    },
    { id: 'pc', name: ['Your PC', 'Votre PC'], icon: tile(plain('pc'), '#8C96A5', '#4A5362') },
  ];
  function section(id) {
    return SECTIONS.find(function (s) {
      return s.id === id;
    });
  }
  function title(id) {
    return word(section(id).name);
  }

  // ---- The language and the theme, beside the clock and in the first window's title bar on a phone ----
  /** The two languages are two addresses. */
  function languages(names) {
    return [
      ['en', 'English', base || './'],
      ['fr', 'Fran\u00e7ais', base ? './' : 'fr/'],
    ]
      .map(function (l) {
        var here = HX.state.lang === l[0];
        return (
          '<a href="' +
          l[2] +
          '" hreflang="' +
          l[0] +
          '" lang="' +
          l[0] +
          '" data-lang="' +
          l[0] +
          '"' +
          (here ? ' aria-current="true"' : '') +
          (names ? '' : ' aria-label="' + l[1] + '" title="' + l[1] + '"') +
          '>' +
          l[0].toUpperCase() +
          '</a>'
        );
      })
      .join('');
  }
  function prefs() {
    var dark = HX.state.theme === 'dark',
      other = dark ? T('Light theme', 'Th\u00e8me clair') : T('Dark theme', 'Th\u00e8me sombre');
    return (
      '<span class="prefs">' +
      languages() +
      '<button type="button" class="with-script" data-do="theme" aria-label="' +
      other +
      '" title="' +
      other +
      '">' +
      Art.glyph(dark ? 'sun' : 'moon', 18) +
      '</button></span>'
    );
  }

  /** What a window's title bar holds. */
  function heading(id, minimized) {
    var name = title(id);
    return (
      section(id).icon(18) +
      '<span>' +
      name +
      '</span>' +
      (id === 'hexway' ? prefs() : '') +
      '<button type="button" class="hide with-script" data-min="' +
      id +
      '" aria-label="' +
      (minimized ? T('Restore ', 'Restaurer ') : T('Minimize ', 'R\u00e9duire ')) +
      name +
      '">' +
      Art.glyph(minimized ? 'maximize' : 'minimize', 14) +
      '</button>'
    );
  }

  // ---- The modules ----
  var MODULES = [
    {
      id: 'hexpick',
      name: 'Hexpick',
      what: [
        'A colour picker. Point at any colour on the screen, click, and its code is copied.',
        "Une pipette. Visez n'importe quelle couleur \u00e0 l'\u00e9cran, cliquez, et son code est copi\u00e9.",
      ],
      here: ["Here: the wallpaper and this page's flat colours.", "Ici : le fond d'\u00e9cran et les aplats de cette page."],
    },
    {
      id: 'hexspan',
      name: 'Hexspan',
      what: [
        'A screen ruler. Draw a line or a box over anything to read its size in pixels.',
        "Une r\u00e8gle d'\u00e9cran. Tracez une ligne ou un cadre o\u00f9 vous voulez pour lire sa taille en pixels.",
      ],
      here: ['Here: anything on this page.', 'Ici : tout ce qui est sur cette page.'],
    },
    {
      id: 'hexsnap',
      name: 'Hexsnap',
      what: [
        'Screenshots, screen recordings and text read from the screen, with an editor for pictures and one for videos.',
        "Captures, vid\u00e9os et texte lu \u00e0 l'\u00e9cran, avec un \u00e9diteur pour les images et un pour les vid\u00e9os.",
      ],
      here: [
        'Here: frame an area and see it cut out. No video, no text.',
        'Ici : cadrez une zone et voyez-la d\u00e9coup\u00e9e. Ni vid\u00e9o, ni texte.',
      ],
    },
    {
      id: 'hexboard',
      name: 'Hexboard',
      what: [
        'A clipboard history. It keeps what you copy, encrypted on your PC, once you have said yes.',
        'Un historique du presse-papiers. Il garde ce que vous copiez, chiffr\u00e9 sur votre PC, une fois que vous avez dit oui.',
      ],
      here: [
        'Here: what you copy on this page, until you close it.',
        "Ici : ce que vous copiez sur cette page, jusqu'\u00e0 sa fermeture.",
      ],
    },
  ];
  /** added: the modules on this page's bar, by id. */
  function mods(added) {
    return MODULES.map(function (m) {
      var on = !!added[m.id],
        open =
          '<button type="button" class="go small" data-use="' +
          m.id +
          '" aria-label="' +
          T('Open ', 'Ouvrir ') +
          m.name +
          '">' +
          T('Open', 'Ouvrir') +
          '</button>',
        turn = on ? T('Remove', 'Retirer') : T('Add', 'Ajouter');
      return (
        '<li class="mod" data-key="' +
        m.id +
        '">' +
        Art.moduleLogo(m.id, 40) +
        '<span class="what"><b>' +
        m.name +
        '</b>' +
        word(m.what) +
        '<span class="here-too desk-only">' +
        word(m.here) +
        '</span></span>' +
        '<span class="acts with-script">' +
        (on ? open : '') +
        '<button type="button" class="plain small" data-mod="' +
        m.id +
        '" aria-label="' +
        turn +
        ' ' +
        m.name +
        '">' +
        turn +
        '</button></span></li>'
      );
    }).join('');
  }

  // ---- The routine ----
  var STEPS = [
    { open: 'looks', zone: [0, 0, 0.5, 1], where: ['in the left half', 'dans la moiti\u00e9 gauche'] },
    { wait: 1 },
    { open: 'ring', zone: [0.5, 0, 0.5, 0.5], where: ['at the top right', 'en haut \u00e0 droite'] },
    { open: 'start', zone: [0.5, 0.5, 0.5, 0.5], where: ['at the bottom right', 'en bas \u00e0 droite'] },
  ];
  function stepWords(s) {
    return s.wait ? T('Waits 1 s', 'Attend 1 s') : T('Opens ', 'Ouvre ') + title(s.open) + ', ' + word(s.where);
  }
  /** at: the step being run, if any. */
  function steps(at) {
    return STEPS.map(function (s, i) {
      return '<li' + (at === i ? ' class="now"' : '') + '>' + stepWords(s) + '</li>';
    }).join('');
  }

  // ---- The screenshots ----
  var PICTURES = [
    {
      file: 'start-premium',
      name: ['Premium', 'Premium'],
      alt: [
        'Start open on the Premium bar, in the dark theme',
        'D\u00e9marrer ouvert sur la barre Premium, en th\u00e8me sombre',
      ],
    },
    {
      file: 'start-console',
      name: ['Console', 'Console'],
      alt: ['Start open on the Console bar, in blue', 'D\u00e9marrer ouvert sur la barre Console, en bleu'],
    },
    {
      file: 'start-glass',
      name: ['Glass dock, dark', 'Dock en verre, sombre'],
      alt: [
        'Start open above a glass dock, in the dark theme',
        "D\u00e9marrer ouvert au-dessus d'un dock en verre, en th\u00e8me sombre",
      ],
    },
    {
      file: 'start-glass-light',
      name: ['Glass dock, light', 'Dock en verre, clair'],
      alt: [
        'Start open above a glass dock, in the light theme',
        "D\u00e9marrer ouvert au-dessus d'un dock en verre, en th\u00e8me clair",
      ],
    },
  ];
  function pictureFile(i, small) {
    return base + 'media/' + PICTURES[i].file + (small ? '-small' : '') + '.webp';
  }
  /** Without script a small picture is a link to the large one. */
  function pictures(at) {
    return (
      '<figure><img loading="lazy" src="' +
      pictureFile(at) +
      '" alt="' +
      word(PICTURES[at].alt) +
      '" width="1600" height="1000"></figure><div class="thumbs">' +
      PICTURES.map(function (p, i) {
        return (
          '<a href="' +
          pictureFile(i) +
          '" data-picture="' +
          i +
          '"' +
          (i === at ? ' aria-current="true"' : '') +
          '><img loading="lazy" src="' +
          pictureFile(i, true) +
          '" alt="" width="360" height="225">' +
          word(p.name) +
          '</a>'
        );
      }).join('') +
      '</div>'
    );
  }

  function more() {
    return (
      Art.glyph('down', 16) +
      T(
        'Keep scrolling: looks, Start, hives, the dock, modules',
        'Faites d\u00e9filer : styles, D\u00e9marrer, ruches, dock, modules',
      )
    );
  }

  return {
    base: base,
    word: word,
    glyph: glyph,
    plate: plate,
    SECTIONS: SECTIONS,
    section: section,
    title: title,
    languages: languages,
    prefs: prefs,
    heading: heading,
    MODULES: MODULES,
    mods: mods,
    STEPS: STEPS,
    stepWords: stepWords,
    steps: steps,
    PICTURES: PICTURES,
    pictureFile: pictureFile,
    pictures: pictures,
    more: more,
  };
})();
