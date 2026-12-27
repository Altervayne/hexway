/*
 * App icons, glyphs and logos. Glyphs are the app's own, from src/ui/glyphs; every app icon is generic and copies no brand. Logos are
 * assets/logo.svg and the modules' own, in colours that are tokens of hexway.css.
 */
var Art = (function () {
  // ---- App icons: 48-unit drawings. `bg` fills the plate edge to edge; without it the drawing sits on a neutral plate. ----
  var DEFS =
    '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>' +
    grad('ic-folder-back', '#E8A434', '#C97F16') +
    grad('ic-folder', '#FFDB7D', '#F5B23C') +
    grad('ic-globe', '#FFFFFF', '#CFE6FF') +
    grad('ic-white', '#FFFFFF', '#E6EAF2') +
    grad('ic-hill', '#58BE6B', '#1F8A4E') +
    grad('ic-hill2', '#2E9E60', '#12633F') +
    grad('ic-nut', '#FFFFFF', '#DCE0E6') +
    grad('ic-cube-t', '#A7E3F2', '#7CC9E2') +
    grad('ic-cube-l', '#3E9BC4', '#2A7FA8') +
    grad('ic-cube-r', '#2A7299', '#1D587A') +
    grad('ic-page', '#FFFFFF', '#ECEFF4') +
    '</defs></svg>';
  function grad(id, a, b) {
    return (
      '<linearGradient id="' +
      id +
      '" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' +
      a +
      '"/><stop offset="1" stop-color="' +
      b +
      '"/></linearGradient>'
    );
  }
  function cube(x, y, s) {
    var a = s * 0.866,
      b = s * 0.5;
    return (
      '<path fill="url(#ic-cube-t)" d="M' +
      x +
      ' ' +
      (y - s) +
      'l' +
      a +
      ' ' +
      b +
      'l' +
      -a +
      ' ' +
      b +
      'l' +
      -a +
      ' ' +
      -b +
      'z"/>' +
      '<path fill="url(#ic-cube-l)" d="M' +
      (x - a) +
      ' ' +
      (y - b) +
      'l' +
      a +
      ' ' +
      b +
      'v' +
      s +
      'l' +
      -a +
      ' ' +
      -b +
      'z"/>' +
      '<path fill="url(#ic-cube-r)" d="M' +
      (x + a) +
      ' ' +
      (y - b) +
      'l' +
      -a +
      ' ' +
      b +
      'v' +
      s +
      'l' +
      a +
      ' ' +
      -b +
      'z"/>'
    );
  }
  var ICONS = {
    files: {
      name: 'Files',
      art: '<path fill="url(#ic-folder-back)" d="M7 13.5a3 3 0 0 1 3-3h9.2a3 3 0 0 1 2.2 1l2.3 2.5H38a3 3 0 0 1 3 3V34H7z"/><rect x="11" y="15.5" width="26" height="14" rx="1.6" fill="#FFF7E6"/><path fill="url(#ic-folder)" d="M7 21.5a2.5 2.5 0 0 1 2.5-2.5h29a2.5 2.5 0 0 1 2.5 2.5V35a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3z"/><path d="M9 20h30" stroke="#FFF0C4" stroke-width="1" stroke-linecap="round"/>',
    },
    browser: {
      name: 'Browser',
      bg: ['#52C0F2', '#1C5CCB'],
      art: '<circle cx="24" cy="24" r="13.5" fill="url(#ic-globe)"/><g fill="none" stroke="#2A74DA" stroke-width="2"><ellipse cx="24" cy="24" rx="5.6" ry="13.5"/><path d="M11.6 19h24.8M11.6 29h24.8"/></g>',
    },
    code: {
      name: 'Code',
      bg: ['#3D4C73', '#1A2238'],
      art: '<g fill="none" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"><path stroke="#74E0D2" d="M17 16l-8 8 8 8"/><path stroke="#74E0D2" d="M31 16l8 8-8 8"/><path stroke="#FFFFFF" d="M27 13.5l-6 21"/></g>',
    },
    terminal: {
      name: 'Terminal',
      bg: ['#3A3F48', '#14161A'],
      art: '<g fill="none" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"><path stroke="#8BEA9B" d="M12 16l8 8-8 8"/><path stroke="#F2F4F7" d="M24.500 32.500H36"/></g>',
    },
    chat: {
      name: 'Chat',
      bg: ['#9A7BFA', '#5631CF'],
      art: '<path fill="#FFFFFF" fill-opacity="0.45" d="M20 12.500h14a5 5 0 0 1 5 5v7a5 5 0 0 1-3 4.600V33l-4.500-3.500H20z"/><path fill="url(#ic-white)" d="M14 15.500h13a5 5 0 0 1 5 5v7a5 5 0 0 1-5 5h-7.500L14 37v-4.500a5 5 0 0 1-5-5v-7a5 5 0 0 1 5-5z"/><g fill="#6A45DE"><circle cx="15.500" cy="24" r="1.900"/><circle cx="20.500" cy="24" r="1.900"/><circle cx="25.500" cy="24" r="1.900"/></g>',
    },
    mail: {
      name: 'Mail',
      bg: ['#FF9A62', '#DE4436'],
      art: '<rect x="9" y="14" width="30" height="21" rx="3.500" fill="url(#ic-white)"/><path d="M10.500 16.500L22 26a3.200 3.200 0 0 0 4 0l11.500-9.500" fill="none" stroke="#E0574A" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round"/>',
    },
    notes: {
      name: 'Notes',
      bg: ['#FFFDF6', '#F3E7C8'],
      art: '<rect width="48" height="13" fill="#F4B32E"/><g stroke="#B9A67C" stroke-width="2" stroke-linecap="round"><path d="M10 21.500h28M10 28.500h28M10 35.500h17"/></g><g fill="#FFFFFF" fill-opacity="0.75"><circle cx="13" cy="6.500" r="1.700"/><circle cx="24" cy="6.500" r="1.700"/><circle cx="35" cy="6.500" r="1.700"/></g>',
    },
    music: {
      name: 'Music',
      bg: ['#FF6C94', '#BE1E72'],
      art: '<g stroke="#FFFFFF" stroke-width="3.600" stroke-linecap="round"><path d="M10.500 21v6M17.250 15.500v17M24 11.500v25M30.750 17.500v13M37.500 21v6"/></g>',
    },
    photos: {
      name: 'Photos',
      bg: ['#7CC8FF', '#DDF3FF'],
      art: '<circle cx="33" cy="16" r="5.500" fill="#FFD65A"/><path fill="url(#ic-hill)" d="M0 36l13-14 12 13 6-6 17 16v3H0z"/><path fill="url(#ic-hill2)" d="M0 42l9-7 12 13H0zM22 48l12-11 14 9v2z"/>',
    },
    sheets: {
      name: 'Sheets',
      bg: ['#3CCB82', '#0E8249'],
      art: '<rect x="10" y="11.500" width="28" height="25" rx="3" fill="url(#ic-white)"/><path d="M10 14.500a3 3 0 0 1 3-3h22a3 3 0 0 1 3 3v4H10z" fill="#0B6B3B"/><path d="M19.300 18.500v18M28.700 18.500v18M10 24.500h28M10 30.500h28" stroke="#8FC9A9" stroke-width="1.600"/>',
    },
    calculator: {
      name: 'Calculator',
      bg: ['#565B66', '#24272D'],
      art: '<rect x="11" y="10" width="26" height="8" rx="2.200" fill="#C9F0D8"/><g fill="#F2F4F7"><rect x="11" y="21.500" width="6.600" height="6" rx="1.800"/><rect x="20.700" y="21.500" width="6.600" height="6" rx="1.800"/><rect x="11" y="31" width="6.600" height="6" rx="1.800"/><rect x="20.700" y="31" width="6.600" height="6" rx="1.800"/></g><rect x="30.400" y="21.500" width="6.600" height="15.500" rx="1.800" fill="#F28C28"/>',
    },
    paintworks: {
      name: 'Paintworks',
      bg: ['#FFFFFF', '#E3E7EE'],
      art: '<g style="mix-blend-mode:multiply"><circle cx="24" cy="18.500" r="8.800" fill="#FFCE1F"/><circle cx="18.500" cy="28" r="8.800" fill="#25B7E8" style="mix-blend-mode:multiply"/><circle cx="29.500" cy="28" r="8.800" fill="#F0458F" style="mix-blend-mode:multiply"/></g>',
    },
    regedit: { name: 'Registry Editor', art: cube(24, 17.5, 8) + cube(17, 29.6, 8) + cube(31, 29.6, 8) },
    settings: {
      name: 'Hexway settings',
      bg: ['#A9AFB9', '#5A616C'],
      art: '<g fill="none" stroke="url(#ic-nut)" stroke-width="3.200" stroke-linejoin="round"><path d="M24 10l12.100 7v14L24 38l-12.100-7V17z"/><circle cx="24" cy="24" r="5"/></g>',
    },
    arcade: {
      name: 'Arcade',
      bg: ['#40305F', '#170E28'],
      art: '<path fill="url(#ic-white)" d="M16 16h16c5 0 7.500 4.500 8.300 10.500.500 4-1 6.500-3.800 6.500-3 0-4-3.500-6.500-3.500H18c-2.500 0-3.500 3.500-6.500 3.500-2.800 0-4.300-2.500-3.800-6.500C8.500 20.500 11 16 16 16z"/><path d="M17.500 19.500v6M14.500 22.500h6" stroke="#4A3670" stroke-width="2.400" stroke-linecap="round"/><circle cx="29.500" cy="24.500" r="1.800" fill="#F28C28"/><circle cx="33" cy="20.800" r="1.800" fill="#25B7E8"/>',
    },
    maps: {
      name: 'Maps',
      bg: ['#E9F3DD', '#BFE0B4'],
      art: '<path d="M-2 34L50 14" stroke="#FFFFFF" stroke-width="7"/><path d="M14 50L30-2" stroke="#FFE08A" stroke-width="5"/><path d="M34 34c0 6 8 6 14 4v12H30z" fill="#8CCBF0"/><path fill="#E5483B" d="M25 9.500a8.500 8.500 0 0 1 8.500 8.500c0 6-8.500 14.500-8.500 14.500S16.500 24 16.500 18A8.500 8.500 0 0 1 25 9.500z"/><circle cx="25" cy="18" r="3.200" fill="#FFFFFF"/>',
    },
    clips: {
      name: 'Clips',
      bg: ['#2FD0C0', '#0A6F84'],
      art: '<rect x="9.500" y="13" width="29" height="22" rx="4" fill="url(#ic-white)"/><path fill="#0F8394" d="M20.500 18.700a1 1 0 0 1 1.500-.9l8.600 5.300a1 1 0 0 1 0 1.700L22 30.200a1 1 0 0 1-1.500-.9z"/>',
    },
    reader: {
      name: 'Reader',
      bg: ['#C97B4E', '#7E3D22'],
      art: '<path fill="url(#ic-page)" d="M24 15.500c-3-2.300-7.500-3-14-3v21c6.500 0 11 .700 14 3 3-2.300 7.500-3 14-3v-21c-6.500 0-11 .700-14 3z"/><path d="M24 15.500v21" stroke="#D9A98C" stroke-width="1.600"/><g stroke="#C9CFD8" stroke-width="1.500" stroke-linecap="round"><path d="M14 18.500c2.500 0 4.500.400 6.500 1M14 23.500c2.500 0 4.500.400 6.500 1M34 18.500c-2.500 0-4.500.400-6.500 1M34 23.500c-2.500 0-4.500.400-6.500 1"/></g>',
    },
    planner: {
      name: 'Planner',
      bg: ['#FFFFFF', '#E8EBF1'],
      art: '<g><rect x="9" y="11" width="8.600" height="24" rx="2.200" fill="#3E7BEE"/><rect x="19.700" y="11" width="8.600" height="16" rx="2.200" fill="#F28C28"/><rect x="30.400" y="11" width="8.600" height="20" rx="2.200" fill="#2DB57A"/></g>',
    },
    disk: {
      name: 'Disk Check',
      art: '<rect x="8" y="17" width="32" height="17" rx="3.500" fill="#8D96A5"/><rect x="8" y="15" width="32" height="15" rx="3.500" fill="#C5CCD8"/><path d="M12.500 25.500h12" stroke="#6C7585" stroke-width="2" stroke-linecap="round"/><circle cx="34.500" cy="25.500" r="1.900" fill="#34C77B"/>',
    },
  };

  // ---- Glyphs, 20-unit canvas, monoline ----
  var GLYPHS = {
    // set
    pencil: 'M4 16L4.5 12.5L13 4L16 7L7.5 15.5ZM11 6L14 9',
    close: 'M5 5L15 15M15 5L5 15',
    check: 'M4 10.5L8 14.5L16 6',
    external: 'M11 4L16 4L16 9M16 4L9 11M14 12L14 16L4 16L4 6L8 6',
    undo: 'M7 5L4 8L7 11M4 8L12 8A4 4 0 0 1 12 16L8 16',
    left: 'M12.5 4.5L7 10L12.5 15.5',
    right: 'M7.5 4.5L13 10L7.5 15.5',
    up: 'M4.5 12.5L10 7L15.5 12.5',
    down: 'M4.5 7.5L10 13L15.5 7.500',
    search: 'M3 8.5A5.5 5.5 0 0 1 14 8.5A5.5 5.5 0 0 1 3 8.5M12.6 12.6L17 17',
    lock: 'M4.5 9L15.5 9L15.5 17L4.5 17ZM7 9L7 6.5A3 3 0 0 1 13 6.5L13 9',
    desktop: 'M2.5 3.5L17.5 3.5L17.5 13.5L2.5 13.5ZM10 13.5L10 16.5M6.5 16.5L13.5 16.5',
    reset: 'M11.1 3.6A6.5 6.5 0 1 1 5 5.8M11 1.5L11 3.7L9 4',
    page: 'M5 2.5L12 2.5L15.5 6L15.5 17.5L5 17.5ZM12 2.5L12 6L15.5 6M7.5 10L13 10M7.5 13L13 13',
    sequence: 'M2.5 7L10.5 7L10.5 13L2.5 13ZM9.5 7L17.5 7L17.5 13L9.5 13Z',
    apps: 'M3.5 3.5L8.5 3.5L8.5 8.5L3.5 8.5ZM11.5 3.5L16.5 3.5L16.5 8.5L11.5 8.5ZM3.5 11.5L8.5 11.5L8.5 16.5L3.5 16.5ZM11.5 11.5L16.5 11.5L16.5 16.5L11.5 16.5Z',
    hexway: 'M2.5 10L6 4L14 4L17.5 10L14 16L6 16ZM2.5 10L17.5 10',
    window: 'M3 4.5L17 4.5L17 15.5L3 15.5ZM3 7.5L17 7.5',
    keyboard: 'M2.5 5.5L17.5 5.5L17.5 14.5L2.5 14.5ZM5.5 8.5L6.5 8.5M9.5 8.5L10.5 8.5M13.5 8.5L14.5 8.5M6.5 11.5L13.5 11.5',
    honeycomb: 'M1.5 10L3.5 6.5L7.5 6.5L9.5 10L7.5 13.5L3.5 13.5ZM10.5 10L12.5 6.5L16.5 6.5L18.5 10L16.5 13.5L12.5 13.5Z',
    taskbar: 'M2.5 3.5L17.5 3.5L17.5 16.5L2.5 16.5ZM2.5 12.5L17.5 12.5M6.5 12.5L6.5 16.5',
    nut: 'M10 2.500L16.500 6.250V13.750L10 17.500L3.500 13.750V6.250ZM7.200 10A2.800 2.800 0 0 1 12.800 10A2.800 2.800 0 0 1 7.200 10',
    // drawn for this page in the same hand
    cloud: 'M6.200 15.500H14a3.500 3.500 0 0 0 .600-6.950A5 5 0 0 0 5.100 9.700 3 3 0 0 0 6.200 15.500z',
    shield: 'M10 2.800l6 2.200v4.700c0 3.600-2.500 6-6 7.500-3.500-1.500-6-3.900-6-7.500V5z',
    mic: 'M7.500 5.500a2.500 2.500 0 0 1 5 0v4a2.500 2.500 0 0 1-5 0zM4.700 9.500a5.300 5.300 0 0 0 10.600 0M10 14.800V17.500',
    wifi: 'M2.500 8a10.600 10.600 0 0 1 15 0M5.300 11.200a6.700 6.700 0 0 1 9.400 0M8 14.300a2.900 2.900 0 0 1 4 0M10 16.600L10 16.700',
    volume: 'M3 8H6L10 4.500V15.500L6 12H3ZM13 7.500a3.600 3.600 0 0 1 0 5M15.200 5.200a7 7 0 0 1 0 9.600',
    battery: 'M2.500 6.500H15.500V13.500H2.500ZM17.800 9V11',
    bell: 'M5 13.500V9a5 5 0 0 1 10 0v4.500l1.300 1.500H3.700zM8.500 17.300h3',
    pin: 'M7 3h6l-.800 5.500L15 11.500H5l2.800-3zM10 11.500V17',
    power: 'M10 3V9.500M6 5.300a6.300 6.300 0 1 0 8 0',
    folder: 'M2.500 5.500H8L10 7.500H17.500V15.500H2.500Z',
    download: 'M10 3.500V12M6.500 9L10 12.500L13.500 9M4 16H16',
    pc: 'M2.500 4H17.500V12.500H2.500ZM7 16H13M10 12.500V16',
    sliders: 'M3 6H9M13 6H17M3 14H7M11 14H17M11 4a2 2 0 0 1 0 4a2 2 0 0 1 0-4M9 12a2 2 0 0 1 0 4a2 2 0 0 1 0-4',
    run: 'M2.500 4.500H17.500V15.500H2.500ZM5.500 8L8 10L5.500 12M10 12.500H14',
    minimize: 'M4.500 10H15.500',
    maximize: 'M4.500 4.500H15.500V15.500H4.500Z',
    snapleft: 'M3 4.500H17V15.500H3ZM10 4.500V15.500M4.500 7V13M6.250 7V13M8 7V13',
    snapright: 'M3 4.500H17V15.500H3ZM10 4.500V15.500M12 7V13M13.750 7V13M15.500 7V13',
    screen: 'M2.500 4H12.500V11.500H2.500ZM15 8H17.500V16H9V13.500M5 15H7',
    pause: 'M7 5V15M13 5V15',
    next: 'M5 5L12 10L5 15ZM15 5V15',
    previous: 'M15 5L8 10L15 15ZM5 5V15',
    moon: 'M15.500 12.500A6.500 6.500 0 1 1 8 4.500a5.200 5.200 0 0 0 7.500 8z',
    focus: 'M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14M10 6V10L12.500 12',
    bluetooth: 'M6 6.500L14 13.500L10 17V3L14 6.500L6 13.500',
    sun: 'M10 6.500a3.500 3.500 0 1 0 0 7a3.500 3.500 0 0 0 0-7M10 2.500V3.500M10 16.500V17.500M2.500 10H3.500M16.500 10H17.500M4.700 4.700L5.400 5.400M14.600 14.600L15.300 15.300M15.300 4.700L14.600 5.400M5.400 14.600L4.700 15.300',
    plus: 'M10 4V16M4 10H16',
    missing: 'M5 2.500H12L15.500 6V17.500H5ZM8 9L12.500 13.500M12.500 9L8 13.500',
    scissors: 'M5 14.500a2 2 0 1 0 .1 0M15 14.500a2 2 0 1 0 .1 0M6.300 14.800L13.500 3M13.700 14.800L6.500 3',
  };
  var FILLED = { battery: 'M4.300 8.300H11.500V11.700H4.300Z' };
  function glyph(name, size, weight) {
    var s = size || 16;
    return (
      '<svg class="glyph" viewBox="0 0 20 20" width="' +
      s +
      '" height="' +
      s +
      '" aria-hidden="true" style="stroke-width:' +
      ((weight || 1.35) * 20) / s +
      '"><path d="' +
      GLYPHS[name] +
      '"/>' +
      (FILLED[name] ? '<path d="' + FILLED[name] + '" fill="currentColor" stroke="none"/>' : '') +
      '</svg>'
    );
  }
  function logo(size) {
    return (
      '<svg class="logo" width="' +
      size +
      '" height="' +
      size +
      '" viewBox="0 0 500 500" aria-hidden="true">' +
      '<path fill="var(--logo-bar)" d="M0 250L16 222.5L484 222.500L500 250L484 277.500L16 277.500Z"/><g fill="var(--logo-bracket)">' +
      '<path d="M125 464.700L32 305L96 305L157 409.700L222.300 409.700L222.300 464.700Z"/><path d="M343 409.700L403.900 305L468 305L375 464.700L277.700 464.700L277.700 409.700Z"/>' +
      '<path d="M277.700 90.300L277.700 35.300L375 35.300L468 195L403.900 195L343 90.300Z"/><path d="M32 195L125 35.300L222.300 35.300L222.300 90.300L157 90.300L96 195Z"/></g></svg>'
    );
  }
  /** An app's icon on its plate; `id` start draws the logo. The drawing scales with the plate. */
  function icon(id) {
    if (id === 'start') {
      return '<span class="ico neutral mine">' + logo(48) + '</span>';
    }
    var a = ICONS[id];
    return (
      '<span class="ico' +
      (a.bg ? '' : ' neutral') +
      '"' +
      (a.bg ? ' style="background:linear-gradient(180deg,' + a.bg[0] + ',' + a.bg[1] + ')"' : '') +
      '><svg viewBox="0 0 48 48" aria-hidden="true">' +
      a.art +
      '</svg></span>'
    );
  }

  /** The modules' logos: Hexway's brackets around each module's own motif. */
  var MODULE_LOGOS = {
    hexpick:
      '<polygon points="125,464.69 32.03,305.012 96.09,305.012 157.03,409.678 222.261,409.678 222.261,464.69" fill="var(--logo-bracket)"/><polygon points="342.97,409.678 403.91,305.012 467.97,305.012 375,464.69 277.739,464.69 277.739,409.678" fill="var(--logo-bracket)"/><polygon points="277.739,90.322 277.739,35.31 375,35.31 467.97,194.988 403.91,194.988 342.97,90.322" fill="var(--logo-bracket)"/><polygon points="32.03,194.988 125,35.31 222.261,35.31 222.261,90.322 157.03,90.322 96.09,194.988" fill="var(--logo-bracket)"/><polygon points="0,250 16.015,222.494 80.075,222.494 80.157,222.494 64.276,250 80.157,277.506 80.075,277.506 16.015,277.506" fill="var(--logo-bar)"/><polygon points="435.724,250 419.843,222.494 419.925,222.494 483.985,222.494 500,250 483.985,277.506 419.925,277.506 419.843,277.506" fill="var(--logo-bar)"/><polygon points="300.465,250 275.232,293.704 224.768,293.704 199.535,250 224.768,206.296 275.232,206.296" fill="var(--logo-motif)"/><polygon points="300.465,148.725 275.232,192.429 224.768,192.429 199.535,148.725 224.768,105.021 275.232,105.021" fill="var(--logo-near)"/><polygon points="300.465,351.275 275.232,394.979 224.768,394.979 199.535,351.275 224.768,307.571 275.232,307.571" fill="var(--logo-far)"/><polygon points="363.065,243.285 312.6,243.285 287.368,199.581 312.6,155.878 363.065,155.878 388.298,199.581" fill="var(--logo-far)"/><polygon points="187.4,344.122 136.935,344.122 111.702,300.419 136.935,256.715 187.4,256.715 212.632,300.419" fill="var(--logo-near)"/><polygon points="187.577,155.57 212.81,199.274 187.577,242.978 137.112,242.978 111.88,199.274 137.112,155.57" fill="var(--logo-far)"/><polygon points="362.888,257.022 388.12,300.726 362.888,344.43 312.423,344.43 287.19,300.726 312.423,257.022" fill="var(--logo-near)"/>',
    hexsnap:
      '<polygon points="125,464.69 32.03,305.012 96.09,305.012 157.03,409.678 222.261,409.678 222.261,464.69" fill="var(--logo-bracket)"/><polygon points="342.97,409.678 403.91,305.012 467.97,305.012 375,464.69 277.739,464.69 277.739,409.678" fill="var(--logo-bracket)"/><polygon points="277.739,90.322 277.739,35.31 375,35.31 467.97,194.988 403.91,194.988 342.97,90.322" fill="var(--logo-bracket)"/><polygon points="32.03,194.988 125,35.31 222.261,35.31 222.261,90.322 157.03,90.322 96.09,194.988" fill="var(--logo-bracket)"/><polygon points="0,250 16.015,222.494 80.075,222.494 80.157,222.494 64.276,250 80.157,277.506 80.075,277.506 16.015,277.506" fill="var(--logo-bar)"/><polygon points="435.724,250 419.843,222.494 419.925,222.494 483.985,222.494 500,250 483.985,277.506 419.925,277.506 419.843,277.506" fill="var(--logo-bar)"/><polygon points="94.433,250 153.857,147.074 220,185.262 97.792,255.819" fill="var(--logo-motif)"/><polygon points="112.799,281.811 178.948,243.62 178.948,384.725 172.216,384.725" fill="var(--logo-motif)"/><polygon points="208.948,384.725 208.948,308.344 331.149,378.897 327.784,384.725" fill="var(--logo-motif)"/><polygon points="280,314.724 402.202,244.171 405.567,250 346.149,352.915" fill="var(--logo-motif)"/><polygon points="321.052,256.381 321.052,115.275 327.784,115.275 387.202,218.19" fill="var(--logo-motif)"/><polygon points="168.856,121.095 172.216,115.275 291.052,115.275 291.052,191.656" fill="var(--logo-motif)"/>',
    hexspan:
      '<polygon points="125,464.69 32.03,305.012 96.09,305.012 157.03,409.678 222.261,409.678 222.261,464.69" fill="var(--logo-bracket)"/><polygon points="342.97,409.678 403.91,305.012 467.97,305.012 375,464.69 277.739,464.69 277.739,409.678" fill="var(--logo-bracket)"/><polygon points="277.739,90.322 277.739,35.31 375,35.31 467.97,194.988 403.91,194.988 342.97,90.322" fill="var(--logo-bracket)"/><polygon points="32.03,194.988 125,35.31 222.261,35.31 222.261,90.322 157.03,90.322 96.09,194.988" fill="var(--logo-bracket)"/><polygon points="0,250 16.015,222.494 80.075,222.494 80.157,222.494 64.276,250 80.157,277.506 80.075,277.506 16.015,277.506" fill="var(--logo-bar)"/><polygon points="435.724,250 419.843,222.494 419.925,222.494 483.985,222.494 500,250 483.985,277.506 419.925,277.506 419.843,277.506" fill="var(--logo-bar)"/><polygon points="148.57,159.223 200.845,159.223 164.316,222.494 335.684,222.494 299.155,159.223 351.351,159.223 403.969,250 351.43,340.777 299.155,340.777 335.684,277.506 164.316,277.506 200.845,340.777 148.649,340.777 96.031,250" fill="var(--logo-bar)"/>',
    hexboard:
      '<polygon points="125,464.69 32.03,305.012 96.09,305.012 157.03,409.678 222.261,409.678 222.261,464.69" fill="var(--logo-bracket)"/><polygon points="342.97,409.678 403.91,305.012 467.97,305.012 375,464.69 277.739,464.69 277.739,409.678" fill="var(--logo-bracket)"/><polygon points="277.739,90.322 277.739,35.31 375,35.31 467.97,194.988 403.91,194.988 342.97,90.322" fill="var(--logo-bracket)"/><polygon points="32.03,194.988 125,35.31 222.261,35.31 222.261,90.322 157.03,90.322 96.09,194.988" fill="var(--logo-bracket)"/><polygon points="0,250 16.015,222.494 80.075,222.494 80.157,222.494 64.276,250 80.157,277.506 80.075,277.506 16.015,277.506" fill="var(--logo-bar)"/><polygon points="435.724,250 419.843,222.494 419.925,222.494 483.985,222.494 500,250 483.985,277.506 419.925,277.506 419.843,277.506" fill="var(--logo-bar)"/><polygon points="152.633,283.237 113.031,214.645 163.838,126.645 265.451,126.645 290.111,169.355 218.383,169.355" fill="var(--logo-bar)"/><polygon points="386.969,285.355 336.162,373.355 234.549,373.355 183.742,285.355 234.549,197.355 336.162,197.355" fill="var(--logo-motif)"/>',
  };
  function moduleLogo(id, size) {
    return (
      '<svg class="logo" width="' +
      size +
      '" height="' +
      size +
      '" viewBox="0 0 500 500" aria-hidden="true">' +
      MODULE_LOGOS[id] +
      '</svg>'
    );
  }

  return {
    DEFS: DEFS,
 icon: icon, glyph: glyph, logo: logo, moduleLogo: moduleLogo, ICONS: ICONS, GLYPHS: GLYPHS };
})();
