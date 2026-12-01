import { esc, formatDate } from '../partials/util.mjs';

export const meta = {
  path: 'changelog/',
  title: 'Changelog — what’s new in Copperwick',
  ogTitle: 'Copperwick changelog',
  description: 'Every Copperwick release, newest first. Free and open source under the MIT License.',
  css: ['pages'],
};

export function render(ctx) {
  const releases = ctx.changelog.releases ?? [];
  const repo = ctx.release.repo;
  const entries = releases
    .map((r) => {
      const id = `v${r.version}`;
      const sections = (r.sections ?? [])
        .map((s) => `<h3>${esc(s.heading)}</h3>
        <ul>${(s.items ?? []).map((item) => `<li>${esc(item)}</li>`).join('')}</ul>`)
        .join('\n        ');
      const tagRepo = r.version === '1.0.0' ? 'nearbycoder/copperwick-site' : repo;
      return `<article class="release" id="${esc(id)}" aria-labelledby="${esc(id)}-title">
      <div class="release-margin">
        <p class="release-date"><time datetime="${esc(r.date)}">${esc(formatDate(r.date))}</time></p>
      </div>
      <div class="release-body">
        <h2 id="${esc(id)}-title"><span class="release-version">${esc(r.version)}</span>${r.title ? ` <span class="release-title">${esc(r.title)}</span>` : ''}</h2>
        ${r.summary ? `<p class="release-summary">${esc(r.summary)}</p>` : ''}
        ${sections}
        <p class="fine"><a href="https://github.com/${esc(tagRepo)}/releases/tag/${esc(id)}">Downloads for ${esc(r.version)} on GitHub</a></p>
      </div>
    </article>`;
    })
    .join('\n');
  return {
    body: `<section class="page-head ledger">
  <div class="wrap">
    <p class="kicker">Changelog</p>
    <h1>What’s new</h1>
    <p class="lede">Every Copperwick release, newest first. Free and open source under the MIT License.</p>
  </div>
</section>
<section class="changelog">
  <div class="wrap">
    ${entries || '<p>No releases yet.</p>'}
  </div>
</section>`,
  };
}
