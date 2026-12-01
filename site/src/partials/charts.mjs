// Example report charts for the home page, generated as static SVG at build time.
// Illustrative sample data only. Marks follow the dataviz specs: 2px lines, ≤24px bars with a 4px
// rounded data end and square baseline, hairline solid grid, text in text tokens, legend for 2+
// series. Each chart ships a visually hidden data table as its accessible alternative.

import { esc } from './util.mjs';

const money = (n) => `$${Math.round(n).toLocaleString('en-US')}`;

/** Path for a column with a rounded top (data end) and a square baseline. */
function columnPath(x, y, w, h, r = 4) {
  const rr = Math.min(r, w / 2, h);
  return `M${x},${y + h}V${y + rr}Q${x},${y} ${x + rr},${y}H${x + w - rr}Q${x + w},${y} ${x + w},${y + rr}V${y + h}Z`;
}

/** Path for a horizontal bar with a rounded right end and a square left baseline. */
function barPath(x, y, w, h, r = 4) {
  const rr = Math.min(r, h / 2, w);
  return `M${x},${y}H${x + w - rr}Q${x + w},${y} ${x + w},${y + rr}V${y + h - rr}Q${x + w},${y + h} ${x + w - rr},${y + h}H${x}Z`;
}

function table(caption, head, rows) {
  return `<div class="sr-only"><table><caption>${esc(caption)}</caption><thead><tr>${head.map((h) => `<th scope="col">${esc(h)}</th>`).join('')}</tr></thead><tbody>${rows.map((r) => `<tr><th scope="row">${esc(r[0])}</th>${r.slice(1).map((c) => `<td>${esc(c)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
}

// Smooth line through points (monotone-ish Catmull-Rom → cubic Bézier).
function smoothPath(points) {
  if (points.length < 2) return '';
  let d = `M${points[0][0].toFixed(1)},${points[0][1].toFixed(1)}`;
  for (let i = 0; i < points.length - 1; i++) {
    const p0 = points[i - 1] ?? points[i];
    const p1 = points[i];
    const p2 = points[i + 1];
    const p3 = points[i + 2] ?? p2;
    const t = 0.18;
    const c1 = [p1[0] + (p2[0] - p0[0]) * t, p1[1] + (p2[1] - p0[1]) * t];
    const c2 = [p2[0] - (p3[0] - p1[0]) * t, p2[1] - (p3[1] - p1[1]) * t];
    d += ` C${c1[0].toFixed(1)},${c1[1].toFixed(1)} ${c2[0].toFixed(1)},${c2[1].toFixed(1)} ${p2[0].toFixed(1)},${p2[1].toFixed(1)}`;
  }
  return d;
}

export function spendingOverTime() {
  const months = ['Dec', 'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov'];
  const values = [3420, 2980, 2760, 2890, 3010, 2950, 3180, 3340, 3120, 2990, 2870, 2810];
  const W = 360;
  const H = 220;
  const pad = { l: 34, r: 50, t: 20, b: 28 };
  const max = 4000;
  const x = (i) => pad.l + (i * (W - pad.l - pad.r)) / (months.length - 1);
  const y = (v) => pad.t + (1 - v / max) * (H - pad.t - pad.b);
  const pts = values.map((v, i) => [x(i), y(v)]);
  const line = smoothPath(pts);
  const area = `${line} L${x(months.length - 1)},${y(0)} L${x(0)},${y(0)} Z`;
  const grid = [0, 1000, 2000, 3000, 4000].map((v) => `<line x1="${pad.l}" x2="${W - pad.r + 8}" y1="${y(v)}" y2="${y(v)}"/>`).join('');
  const yTicks = [0, 1000, 2000, 3000, 4000].map((v) => `<text x="${pad.l - 8}" y="${y(v) + 4}" text-anchor="end">${v === 0 ? '0' : `${v / 1000}K`}</text>`).join('');
  const xTicks = months.map((m, i) => `<text x="${x(i)}" y="${H - 8}" text-anchor="middle">${m[0]}</text>`).join('');
  const last = pts[pts.length - 1];
  const hits = values.map((v, i) => `<circle class="hit" cx="${x(i)}" cy="${y(v)}" r="12"><title>${months[i]}: ${money(v)}</title></circle>`).join('');
  return `<figure class="chart-card" data-reveal>
  <figcaption><h3>Spending over time</h3><p class="fine">Twelve months, every account</p></figcaption>
  <svg class="chart chart--line" viewBox="0 0 ${W} ${H}" aria-hidden="true" focusable="false">
    <g class="chart-grid">${grid}</g>
    <g class="chart-axis">${yTicks}${xTicks}</g>
    <path class="chart-area" d="${area}"/>
    <path class="chart-line draw" d="${line}" pathLength="1"/>
    <g class="chart-note"><path d="M${x(0) + 8},${y(values[0]) - 7} q 14 -9 28 -3" pathLength="1" class="draw draw--late"/><text x="${x(0) + 40}" y="${y(values[0]) - 6}">holidays</text></g>
    <circle class="chart-dot pop" cx="${last[0]}" cy="${last[1]}" r="4.5"/>
    <text class="chart-label pop" x="${last[0] + 10}" y="${last[1] + 4}">${money(values[values.length - 1])}</text>
    <g class="chart-hits">${hits}</g>
  </svg>
  ${table('Monthly spending, example data', ['Month', 'Spent'], months.map((m, i) => [m, money(values[i])]))}
</figure>`;
}

export function cashFlow() {
  const months = ['Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov'];
  const income = [4250, 4250, 4900, 4250, 4250, 4250];
  const spent = [3180, 3340, 3120, 2990, 2870, 2810];
  const W = 360;
  const H = 220;
  const pad = { l: 34, r: 6, t: 24, b: 28 };
  const max = 5000;
  const band = (W - pad.l - pad.r) / months.length;
  const bw = 16;
  const gap = 2;
  const y = (v) => pad.t + (1 - v / max) * (H - pad.t - pad.b);
  const base = y(0);
  const grid = [0, 1000, 2000, 3000, 4000, 5000].map((v) => `<line x1="${pad.l}" x2="${W - pad.r}" y1="${y(v)}" y2="${y(v)}"/>`).join('');
  const yTicks = [0, 1000, 2000, 3000, 4000, 5000].map((v) => `<text x="${pad.l - 8}" y="${y(v) + 4}" text-anchor="end">${v === 0 ? '0' : `${v / 1000}K`}</text>`).join('');
  let bars = '';
  let ticks = '';
  months.forEach((m, i) => {
    const cxm = pad.l + band * i + band / 2;
    const x1 = cxm - bw - gap / 2;
    const x2 = cxm + gap / 2;
    bars += `<path class="bar bar--in grow" style="--i:${i}" d="${columnPath(x1, y(income[i]), bw, base - y(income[i]))}"><title>${m} money in: ${money(income[i])}</title></path>`;
    bars += `<path class="bar bar--out grow" style="--i:${i}" d="${columnPath(x2, y(spent[i]), bw, base - y(spent[i]))}"><title>${m} money out: ${money(spent[i])}</title></path>`;
    ticks += `<text x="${cxm}" y="${H - 8}" text-anchor="middle">${m}</text>`;
  });
  const lastX = pad.l + band * (months.length - 1) + band / 2;
  const saved = income.at(-1) - spent.at(-1);
  return `<figure class="chart-card" data-reveal>
  <figcaption><h3>Cash flow</h3><p class="fine">What came in and what went out, by month</p></figcaption>
  <ul class="chart-legend" aria-hidden="true"><li><span class="swatch swatch--in"></span>Money in</li><li><span class="swatch swatch--out"></span>Money out</li></ul>
  <svg class="chart chart--bars" viewBox="0 0 ${W} ${H}" aria-hidden="true" focusable="false">
    <g class="chart-grid">${grid}</g>
    <g class="chart-axis">${yTicks}${ticks}</g>
    <g>${bars}</g>
    <text class="chart-label pop" x="${lastX}" y="${y(income.at(-1)) - 10}" text-anchor="middle">+${money(saved)}</text>
  </svg>
  ${table('Cash flow by month, example data', ['Month', 'Money in', 'Money out'], months.map((m, i) => [m, money(income[i]), money(spent[i])]))}
</figure>`;
}

export function byCategory() {
  const rows = [
    ['Housing', 1250],
    ['Groceries', 413],
    ['Utilities', 214],
    ['Transport', 186],
    ['Dining out', 168],
    ['Health', 142],
  ];
  const W = 360;
  const H = 220;
  const pad = { l: 92, r: 56, t: 8, b: 8 };
  const max = 1300;
  const rowH = (H - pad.t - pad.b) / rows.length;
  const bh = 16;
  const x = (v) => (v / max) * (W - pad.l - pad.r);
  let marks = '';
  rows.forEach(([name, v], i) => {
    const yy = pad.t + rowH * i + (rowH - bh) / 2;
    marks += `<text class="chart-cat" x="${pad.l - 10}" y="${yy + bh / 2 + 4.5}" text-anchor="end">${name}</text>`;
    marks += `<path class="bar bar--out grow-x" style="--i:${i}" d="${barPath(pad.l, yy, x(v), bh)}"><title>${name}: ${money(v)}</title></path>`;
    marks += `<text class="chart-value pop" style="--i:${i}" x="${pad.l + x(v) + 8}" y="${yy + bh / 2 + 4.5}">${money(v)}</text>`;
  });
  return `<figure class="chart-card" data-reveal>
  <figcaption><h3>Where it went</h3><p class="fine">October, top categories</p></figcaption>
  <svg class="chart chart--hbars" viewBox="0 0 ${W} ${H}" aria-hidden="true" focusable="false">
    <line class="chart-baseline" x1="${pad.l}" x2="${pad.l}" y1="${pad.t - 4}" y2="${H - pad.b + 4}"/>
    ${marks}
  </svg>
  ${table('Spending by category in October, example data', ['Category', 'Spent'], rows.map(([n, v]) => [n, money(v)]))}
</figure>`;
}
