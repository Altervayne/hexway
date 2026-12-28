/*
 * Says whether docs/ is ready to be published, and exits with 1 when it is not: something is still to come, a page is older than its
 * source, a local address leads nowhere, or a page would ask another site for something. Run: node scripts/check-site.js
 */
const fs = require('fs');
const path = require('path');
const facts = require('./site/facts.js');
const { DOCS, PAGES, render } = require('./site/build.js');

const FIRST_VIEW_LIMIT = 400 * 1024;
const problems = [];

for (const name of ['version', 'download', 'source', 'screenshots']) {
  if (!facts[name]) {
    problems.push(`scripts/site/facts.js: ${name} is to come`);
  }
}
for (const name of ['download', 'source']) {
  if (facts[name] && !/^https:\/\//.test(facts[name])) {
    problems.push(`scripts/site/facts.js: ${name} is not an https address`);
  }
}
// A small release keeps the pictures of the one it mends.
const series = (version) => version.split('.').slice(0, 2).join('.');
if (facts.version && facts.screenshots && series(facts.version) !== series(facts.screenshots)) {
  problems.push(`scripts/site/facts.js: the pictures show ${facts.screenshots}, the download is ${facts.version}`);
}

for (const lang of Object.keys(PAGES)) {
  const name = 'docs/' + PAGES[lang];
  const file = path.join(DOCS, PAGES[lang]);
  if (!fs.existsSync(file)) {
    problems.push(name + ' is missing');
    continue;
  }
  const page = fs.readFileSync(file, 'utf8').replace(/\r/g, '');
  if (page !== render(lang, facts)) {
    problems.push(`${name} is older than its source: node scripts/site/build.js`);
  }
  if (/to-come/.test(page)) {
    problems.push(name + ' still says that something is to come');
  }
  const here = path.dirname(file);
  const first = new Set([file]);
  for (const [tag, address] of page.matchAll(/<\w+[^>]*? (?:src|href)="([^"]*)"[^>]*>/g)) {
    const loads = /^<(script|img)\b/.test(tag) || /rel="(stylesheet|icon|apple-touch-icon)"/.test(tag);
    if (/^https?:|^\/\//.test(address)) {
      if (loads) {
        problems.push(`${name} loads ${address} from another site`);
      }
    } else if (address.startsWith('#')) {
      if (address !== '#to-come' && !page.includes(`id="${address.slice(1)}"`)) {
        problems.push(`${name} links to ${address}, which it does not have`);
      }
    } else {
      const target = path.join(here, address);
      const found =
        fs.existsSync(target) && (!fs.statSync(target).isDirectory() || fs.existsSync(path.join(target, 'index.html')));
      if (!found) {
        problems.push(`${name} links to ${address}, which does not exist`);
      } else if (loads && !/loading="lazy"|apple-touch-icon/.test(tag)) {
        first.add(target);
      }
    }
  }
  const share = /og:image" content="https:\/\/hexway\.douay\.me\/([^"]+)"/.exec(page);
  if (!share || !fs.existsSync(path.join(DOCS, share[1]))) {
    problems.push(name + ' has no share picture');
  }
  first.add(path.join(DOCS, 'assets/wall-dark.webp'));
  const weight = [...first].reduce((sum, one) => sum + fs.statSync(one).size, 0);
  console.log(`${name}: first view ${Math.round(weight / 1024)} KB before compression`);
  if (weight > FIRST_VIEW_LIMIT) {
    problems.push(`${name}: the first view is over ${FIRST_VIEW_LIMIT / 1024} KB`);
  }
}
for (const file of fs.readdirSync(path.join(DOCS, 'assets')).filter((f) => f.endsWith('.css'))) {
  if (/url\(\s*['"]?(?:https?:)?\/\/|@import/.test(fs.readFileSync(path.join(DOCS, 'assets', file), 'utf8'))) {
    problems.push(`docs/assets/${file} loads something from another site`);
  }
}
if (!fs.existsSync(path.join(DOCS, 'CNAME')) || fs.readFileSync(path.join(DOCS, 'CNAME'), 'utf8').trim() !== 'hexway.douay.me') {
  problems.push('docs/CNAME does not say hexway.douay.me');
}

problems.forEach((p) => console.log('- ' + p));
console.log(problems.length ? 'Not ready to publish.' : 'Ready to publish.');
process.exitCode = problems.length ? 1 : 0;
