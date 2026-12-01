// The privacy-section vault: a round door (dial, wheel, bolts, hinge) that unlocks and swings open
// in 3D to reveal the ledger kept inside. Layers: frame → interior → door (front/back faces) → hinges.
// Fixed colours: the vault sits on the dark band in both themes.

const C = 200; // centre of the 400×400 frame
const DOOR_R = 134;

function rivets(cx, cy, r, count, size, fill) {
  let out = '';
  for (let i = 0; i < count; i++) {
    const a = (i / count) * Math.PI * 2;
    out += `<circle cx="${(cx + Math.cos(a) * r).toFixed(1)}" cy="${(cy + Math.sin(a) * r).toFixed(1)}" r="${size}" fill="${fill}"/>`;
  }
  return out;
}

function frame() {
  const corner = (x, y) => `<circle cx="${x}" cy="${y}" r="6" fill="#2a211b"/><circle cx="${x - 1.2}" cy="${y - 1.2}" r="3.4" fill="#7b6655"/>`;
  return `<svg class="vault-layer vault-frame" viewBox="0 0 400 400" aria-hidden="true" focusable="false">
  <rect x="4" y="4" width="392" height="392" rx="30" fill="#2c231d"/>
  <rect x="12" y="12" width="376" height="376" rx="24" fill="#40342b" stroke="#57473a" stroke-width="2"/>
  <rect x="22" y="22" width="356" height="356" rx="18" fill="none" stroke="#2c231d" stroke-width="2" opacity=".6"/>
  ${corner(42, 42)}${corner(358, 42)}${corner(42, 358)}${corner(358, 358)}
  <circle cx="${C}" cy="${C}" r="156" fill="#2a211b"/>
  <circle cx="${C}" cy="${C}" r="152" fill="#5a4839"/>
  <circle cx="${C}" cy="${C}" r="152" fill="none" stroke="#7d6553" stroke-width="2"/>
  <circle cx="${C}" cy="${C}" r="141" fill="#1d1713"/>
  ${rivets(C, C, 146, 36, 1.6, '#8c735e')}
</svg>`;
}

function interior() {
  return `<svg class="vault-layer vault-interior" viewBox="0 0 400 400" aria-hidden="true" focusable="false">
  <defs>
    <radialGradient id="vault-glow" cx="0.5" cy="0.42" r="0.6">
      <stop offset="0" stop-color="#f3b57c" stop-opacity=".55"/>
      <stop offset=".45" stop-color="#b4643a" stop-opacity=".22"/>
      <stop offset="1" stop-color="#1d1713" stop-opacity="0"/>
    </radialGradient>
    <clipPath id="vault-clip"><circle cx="${C}" cy="${C}" r="139"/></clipPath>
  </defs>
  <g clip-path="url(#vault-clip)">
    <rect x="0" y="0" width="400" height="400" fill="#17120f"/>
    <rect class="vault-glow" x="0" y="0" width="400" height="400" fill="url(#vault-glow)"/>
    <path d="M60 252h280v10H60z" fill="#3e3027"/>
    <path d="M60 262h280v4H60z" fill="#120e0b" opacity=".7"/>
    <g class="vault-ledger">
      <rect x="146" y="122" width="108" height="130" rx="7" fill="#8a4626"/>
      <rect x="146" y="122" width="18" height="130" rx="4" fill="#64321a"/>
      <path d="M164 128h84M164 246h84" stroke="#b4643a" stroke-width="2" opacity=".7"/>
      <rect x="176" y="150" width="64" height="26" rx="3" fill="#f3e4c9"/>
      <text x="208" y="167.5" text-anchor="middle" font-family="IBM Plex Mono, monospace" font-size="11" font-weight="600" letter-spacing="1.5" fill="#3a2a1f">LEDGER</text>
      <path d="M254 122v18l-14-18zM254 252v-18l-14 18z" fill="#d9a066"/>
      <path d="M176 192h64M176 202h50M176 212h58" stroke="#c98c5c" stroke-width="2" stroke-linecap="round" opacity=".55"/>
    </g>
    <g class="vault-coins">
      <ellipse cx="292" cy="250" rx="22" ry="6" fill="#7e4321"/>
      <rect x="270" y="226" width="44" height="24" fill="#b4643a"/>
      <path d="M270 232h44M270 238h44M270 244h44" stroke="#8a4626" stroke-width="1.5"/>
      <ellipse cx="292" cy="226" rx="22" ry="6" fill="#e3a271"/>
      <ellipse cx="292" cy="226" rx="14" ry="3.6" fill="none" stroke="#b4643a" stroke-width="1.4"/>
    </g>
    <g class="vault-candle">
      <rect x="98" y="206" width="18" height="46" rx="3" fill="#efe2cc"/>
      <path d="M107 206v-7" stroke="#2a211b" stroke-width="2" stroke-linecap="round"/>
      <path class="vault-flame" d="M107 176c5 6 7.5 10.5 7.5 14.5a7.5 7.5 0 0 1-15 0c0-4 2.5-8.5 7.5-14.5Z" fill="#ffd9a3"/>
      <path class="vault-flame" d="M107 186c2.2 2.6 3.2 4.6 3.2 6.3a3.2 3.2 0 0 1-6.4 0c0-1.7 1-3.7 3.2-6.3Z" fill="#fff6e5"/>
    </g>
    <g transform="rotate(-5 198 296)">
      <rect x="150" y="282" width="96" height="26" rx="4" fill="#f3e4c9"/>
      <circle cx="160" cy="295" r="3" fill="#17120f"/>
      <text x="203" y="299" text-anchor="middle" font-family="IBM Plex Mono, monospace" font-size="10" font-weight="600" letter-spacing="1.2" fill="#3a2a1f">ENCRYPTED</text>
    </g>
  </g>
  <circle cx="${C}" cy="${C}" r="139" fill="none" stroke="#000" stroke-opacity=".55" stroke-width="12"/>
</svg>`;
}

function bolts() {
  let out = '';
  for (let i = 0; i < 8; i++) {
    const angle = i * 45 + 22.5;
    out += `<g transform="rotate(${angle} 150 150)"><rect class="vault-bolt" x="${150 + 116}" y="141" width="34" height="18" rx="5" fill="#d9d0c3" stroke="#6f6356" stroke-width="1.5"/></g>`;
  }
  return out;
}

function doorFront() {
  const spokes = [0, 90, 180, 270].map((a) => `<g transform="rotate(${a} 150 168)"><rect x="146" y="116" width="8" height="40" rx="3" fill="#ead2b4"/><circle cx="150" cy="114" r="7.5" fill="#f4e3cb" stroke="#8a5a3a" stroke-width="1.5"/></g>`).join('');
  const ticks = Array.from({ length: 40 }, (_, i) => {
    const long = i % 5 === 0;
    return `<line x1="150" y1="${66 - 19}" x2="150" y2="${66 - (long ? 13.5 : 16)}" stroke="#f3e4c9" stroke-width="${long ? 1.6 : 1}" transform="rotate(${i * 9} 150 66)"/>`;
  }).join('');
  return `<svg class="vault-layer" viewBox="0 0 300 300" aria-hidden="true" focusable="false">
  <defs>
    <radialGradient id="door-sheen" cx="0.36" cy="0.3" r="0.85">
      <stop offset="0" stop-color="#eaa877"/>
      <stop offset=".45" stop-color="#b9693d"/>
      <stop offset="1" stop-color="#7a3d1e"/>
    </radialGradient>
  </defs>
  <g class="vault-bolts">${bolts()}</g>
  <circle cx="150" cy="150" r="${DOOR_R}" fill="url(#door-sheen)"/>
  <circle cx="150" cy="150" r="${DOOR_R}" fill="none" stroke="#5e2d14" stroke-width="3"/>
  <circle cx="150" cy="150" r="121" fill="none" stroke="#f0bd8f" stroke-opacity=".45" stroke-width="2"/>
  <circle cx="150" cy="150" r="111" fill="none" stroke="#6a3318" stroke-opacity=".45" stroke-width="7"/>
  ${rivets(150, 150, 127, 28, 2.1, '#f2c59b')}
  <g class="vault-wheel">
    <circle cx="150" cy="168" r="42" fill="none" stroke="#5e2d14" stroke-opacity=".35" stroke-width="10"/>
    ${spokes}
    <circle cx="150" cy="168" r="16" fill="#f4e3cb" stroke="#8a5a3a" stroke-width="2"/>
    <circle cx="150" cy="168" r="6" fill="#b4643a"/>
  </g>
  <path d="M150 42l-5 -8h10z" fill="#f4e3cb"/>
  <g class="vault-dial">
    <circle cx="150" cy="66" r="22" fill="#2a2520" stroke="#e5b98f" stroke-width="2.5"/>
    ${ticks}
    <circle cx="150" cy="66" r="8" fill="#46392f" stroke="#e5b98f" stroke-width="1.5"/>
    <path d="M150 59v-6" stroke="#f3b57c" stroke-width="2.5" stroke-linecap="round"/>
  </g>
</svg>`;
}

function doorBack() {
  return `<svg class="vault-layer" viewBox="0 0 300 300" aria-hidden="true" focusable="false">
  <circle cx="150" cy="150" r="${DOOR_R}" fill="#5c3019"/>
  <circle cx="150" cy="150" r="${DOOR_R}" fill="none" stroke="#3f1f0f" stroke-width="3"/>
  <circle cx="150" cy="150" r="104" fill="#6e3a1f" stroke="#3f1f0f" stroke-width="2"/>
  <path d="M60 150h180M150 60v180" stroke="#2c160b" stroke-width="12" stroke-linecap="round" opacity=".75"/>
  <path d="M86 86l128 128M214 86 86 214" stroke="#2c160b" stroke-width="8" stroke-linecap="round" opacity=".45"/>
  <circle cx="150" cy="150" r="30" fill="#8a4a28" stroke="#2c160b" stroke-width="3"/>
  ${rivets(150, 150, 30, 12, 3, '#2c160b')}
  ${rivets(150, 150, 118, 20, 2, '#3f1f0f')}
</svg>`;
}

function hinges() {
  const knuckle = (y) => `<rect x="56" y="${y}" width="20" height="46" rx="7" fill="#7b6655" stroke="#2a211b" stroke-width="2"/><rect x="60" y="${y + 4}" width="5" height="38" rx="2.5" fill="#a58c76" opacity=".7"/><path d="M56 ${y + 23}h20" stroke="#2a211b" stroke-width="2"/>`;
  return `<svg class="vault-layer vault-hinges" viewBox="0 0 400 400" aria-hidden="true" focusable="false">${knuckle(96)}${knuckle(258)}</svg>`;
}

export function vault() {
  return `<div class="vault" data-vault>
  <div class="vault-stage">
    ${frame()}
    ${interior()}
    <div class="vault-door">
      <div class="vault-face vault-front">${doorFront()}</div>
      <div class="vault-face vault-back">${doorBack()}</div>
    </div>
    ${hinges()}
  </div>
  <button class="btn btn-quiet btn-small vault-toggle" type="button" data-vault-toggle hidden>Close the vault</button>
</div>`;
}
