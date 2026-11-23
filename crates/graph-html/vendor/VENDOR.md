# Vendored files

What a page made with `html.graph` loads, kept here so that nothing is fetched from a CDN
while a page runs (`graph_html::assets` serves them; the notebook takes them from here).
Each was taken once, on 2026-11-22, from the npm registry tarball of a pinned version that
had been published for at least two weeks; the tarball's `sha512` was checked against the
registry's `dist.integrity`, and the one file used was copied out unchanged. `SHA256SUMS`
lists the files as they are here (`sha256sum -c SHA256SUMS`).

| File | Package and version | File in the tarball | Licence | sha256 of the tarball |
| --- | --- | --- | --- | --- |
| `daisyui.css` | `daisyui@5.7.50` | `daisyui.css` (every component, prebuilt) | MIT | `e8e51df2ac7b077a512242bca51433a95c9b35f6d5b76faec98ce964aba8424c` |
| `tailwind-browser.js` | `@tailwindcss/browser@4.3.5` | `dist/index.global.js` | MIT | `2e711e2a15c5cb47d247aa6702cfd46d6076f395a6e50e040140202b26a57f49` |
| `htmx.min.js` | `htmx.org@2.0.11` | `dist/htmx.min.js` | 0BSD | `165a2655073e9e6e55e307a7c74e8ebcdb76afb7701f9c16cfd106a13add408e` |
| `idiomorph.min.js` | `idiomorph@0.8.0` | `dist/idiomorph.min.js` | 0BSD | `c2b48584153f0167b5c98cb815576338ccd82a97378e53fbf29d139dfd67207e` |
| `idiomorph-ext.min.js` | `idiomorph@0.8.0` | `dist/idiomorph-ext.min.js` (idiomorph and its htmx extension `morph`) | 0BSD | same tarball |
| `vega.min.js` | `vega@5.33.1` | `build/vega.min.js` | BSD-3-Clause | `1b8504b6731c5311be3269c4d84ca996a5cc293bc772283293ede20c490e16c3` |
| `vega-lite.min.js` | `vega-lite@5.23.0` | `build/vega-lite.min.js` | BSD-3-Clause | `e4cbfdd8f6f1abe381c59cd558fd6a559c12b1496bfdf2e0c3295263a40fe4da` |
| `vega-embed.min.js` | `vega-embed@6.29.0` | `build/vega-embed.min.js` | BSD-3-Clause | `ecf1ee709c2bac9e0a4ead6908114b05b62c71493e10a8a4308109bb070f8eb1` |
| `graph-patch.js` | this repository | | the repository's | |

Tarballs: `https://registry.npmjs.org/<package>/-/<name>-<version>.tgz`. The licence files
are in `licences/`, each as its package ships it; `vega`'s tarball has none, so its file is
the repository's at the tag (`https://raw.githubusercontent.com/vega/vega/v5.33.1/LICENSE`).

Why these:

- **daisyUI's prebuilt CSS** has every component class (`btn`, `card`, …), so a page needs no
  build step. It is 1.1 MB (about 140 kB gzipped).
- **Tailwind's browser build** makes the utility classes a page uses (`mt-4`, `w-full`,
  `justify-end`) in the browser, from the classes it sees, so a class that arrives while the
  program runs works too. A fixed utility stylesheet would be smaller to run and could not
  do that.
- **idiomorph** is htmx's own morphing library: it changes the page into new HTML and keeps
  the elements whose `id`s are in both. It is what is used when only HTML text is known;
  `graph-patch.js` applies exact ops when the server knows them.
- **Vega-Lite 5** is what the MIME type `application/vnd.vegalite.v5+json` means, which is
  what `plot.graph` makes and what Jupyter front ends read.

To move to a newer version: download the tarball into a fresh directory, check it against
the registry's integrity value, copy the one file, and update this table and `SHA256SUMS`.
