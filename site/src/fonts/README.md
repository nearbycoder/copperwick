# Fonts

All fonts are licensed under the SIL Open Font License 1.1 (see the `OFL-*.txt` files next to them)
and are self-hosted. The site makes no requests to font CDNs.

| File | Source | Notes |
| --- | --- | --- |
| `fraunces-soft.woff2` | `@fontsource-variable/fraunces@5.3.0`, `fraunces-latin-full-normal.woff2` | Instanced with fontTools: `SOFT=100`, `WONK=0` pinned; `opsz` 20–144 and `wght` 300–800 kept variable. Latin subset. |
| `inter.woff2` | `@fontsource-variable/inter@5.3.0`, `inter-latin-wght-normal.woff2` | Variable weight 100–900. Latin subset. |
| `plex-mono-400.woff2`, `plex-mono-600.woff2` | `@fontsource/ibm-plex-mono@5.3.0`, `ibm-plex-mono-latin-{400,600}-normal.woff2` | Receipt figures. Latin subset. |

To recreate the Fraunces cut:

```sh
npm pack @fontsource-variable/fraunces@5.3.0 && tar -xzf fontsource-variable-fraunces-5.3.0.tgz
uv run --with fonttools --with brotli python - <<'PY'
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
f = instancer.instantiateVariableFont(
    TTFont("package/files/fraunces-latin-full-normal.woff2"),
    {"WONK": 0, "SOFT": 100, "opsz": (20, 144), "wght": (300, 800)}, updateFontNames=False)
f.flavor = "woff2"; f.save("fraunces-soft.woff2")
PY
```

Metric-matched fallback faces (`size-adjust`, `ascent-override`, …) in `src/styles/fonts.css` were
computed with `@capsizecss/core` + `@capsizecss/metrics` so text doesn't jump when the web fonts
arrive.
