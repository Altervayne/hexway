/*
 * What the page cannot know until a release exists. null means to come: the page then says so, and scripts/check-site.js fails.
 * After a change: node scripts/site/build.js
 */
module.exports = {
  /** The version the download holds, such as '1.4.2'. */
  version: '1.4.4',
  /** The full address the setup file is downloaded from. */
  download: 'https://github.com/Altervayne/hexway/releases/latest',
  /** The full address of the source code. */
  source: 'https://github.com/Altervayne/hexway',
  /** The version of Hexway the four pictures in docs/media show. For 1.4.0 they come from its test build of 2026-12-26; retake them with the next update. */
  screenshots: '1.4.0',

  licence: { name: 'AGPL-3.0', address: 'https://www.gnu.org/licenses/agpl-3.0.html' },
};
