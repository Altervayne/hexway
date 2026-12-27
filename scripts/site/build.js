/*
 * Writes docs/index.html and docs/fr/index.html from page.html, fr.js and facts.js: each page whole in its own language, with the
 * markup its scripts would draw first. Run: node scripts/site/build.js
 */
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const DOCS = path.join(__dirname, '../../docs');
const FRENCH = require('./fr.js');
const PAGES = { en: 'index.html', fr: 'fr/index.html' };
const DESCRIPTION = {
  en: 'Hexway is a taskbar and Start menu for Windows 11. Try its bar, its dock and its modules on this page.',
  fr: 'Hexway est une barre des tâches et un menu Démarrer pour Windows 11. Essayez sa barre, son dock et ses modules sur cette page.',
};

/** The page's own drawing code, run without a browser. Nothing drawn here measures text, so the canvas can stay empty. */
function drawings(lang, base) {
  const context = vm.createContext({
    document: {
      documentElement: { lang, dataset: { base } },
      createElement: () => ({ getContext: () => ({}) }),
    },
  });
  for (const file of ['art.js', 'hexway.js', 'parts.js']) {
    vm.runInContext(fs.readFileSync(path.join(DOCS, 'assets', file), 'utf8'), context, { filename: file });
  }
  return vm.runInContext('({ Art, HX, Parts })', context);
}

function render(lang, facts) {
  const french = lang === 'fr';
  const base = french ? '../' : '';
  const { Art, HX, Parts } = drawings(lang, base);
  const T = HX.T;
  const attr = (text) => text.replace(/&/g, '&amp;').replace(/"/g, '&quot;');
  const link = (address) => (address ? `href="${attr(address)}"` : 'href="#to-come"');
  const missing = [
    !facts.version && T('version', 'version'),
    !facts.download && T('download address', 'adresse de téléchargement'),
    !facts.source && T('source address', 'adresse du code source'),
  ].filter(Boolean);

  const parts = {
    root: () => base,
    base: () => (base ? ` data-base="${base}"` : ''),
    address: () => 'https://hexway.douay.me/' + (french ? 'fr/' : ''),
    description: () => T(DESCRIPTION.en, DESCRIPTION.fr),
    drawings: () => Art.DEFS,
    get: () =>
      `<button type="button" class="go phone-only with-script" data-send>${T('Send this page to my PC', 'Envoyer cette page à mon PC')}</button>` +
      `<a class="go desk-only" data-get="setup" ${link(facts.download)}>${T('Download for Windows 11', 'Télécharger pour Windows 11')}</a>` +
      `<a class="plain" data-get="source" ${link(facts.source)}>${T('Source code', 'Code source')}</a>` +
      '<span class="soon phone-only" role="status" style="margin:0"></span>',
    soon: () =>
      (facts.version ? `Version ${facts.version}. ` : '') +
      (missing.length ? `<i class="to-come">${T('To come: ', 'À venir : ')}${missing.join(', ')}.</i> ` : '') +
      `${T('Licence: ', 'Licence : ')}<a class="link" href="${facts.licence.address}" rel="license noopener">${facts.licence.name}</a>.`,
    trial: () =>
      facts.screenshots
        ? ''
        : `<p class="soon"><i class="to-come">${T('Trial pictures, final ones to come', "Images d'essai, les définitives sont à venir")}</i></p>`,
    more: () => Parts.more(),
    steps: () => Parts.steps(-1),
    mods: () => Parts.mods({}),
    pictures: () => Parts.pictures(0),
    ring: () => HX.plainRing('premium', 0, 0, 0),
    title: (id) => Parts.heading(id, false),
  };

  return fs
    .readFileSync(path.join(__dirname, 'page.html'), 'utf8')
    .replace(/\r/g, '')
    .replace(/<(\w+)([^>]*?) data-t="([^"]+)"([^>]*)>([\s\S]*?)<\/\1>/g, (whole, tag, before, key, after, english) => {
      if (french && !(key in FRENCH)) {
        throw new Error('fr.js has no ' + key);
      }
      return `<${tag}${before}${after}>${T(english, FRENCH[key])}</${tag}>`;
    })
    .replace(/\{\{([^{}]+)\}\}/g, (whole, inside) => {
      if (inside.includes('|')) {
        return T(...inside.split('|'));
      }
      const [name, ...rest] = inside.split(' ');
      return parts[name](...rest);
    });
}

module.exports = { DOCS, PAGES, render };

if (require.main === module) {
  const facts = require('./facts.js');
  for (const lang of Object.keys(PAGES)) {
    fs.writeFileSync(path.join(DOCS, PAGES[lang]), render(lang, facts));
    console.log('docs/' + PAGES[lang]);
  }
}
