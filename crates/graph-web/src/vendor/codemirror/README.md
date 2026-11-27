CodeMirror 6, the editor of the notebook's code cells, the Markdown cells and the Rust tab
(MIT; https://codemirror.net)

`codemirror.min.js` is one minified bundle of the packages below, made with esbuild from
`cm-entry.js` (which lists what is exported) and defining one global, `CM`:

| package | version |
| --- | --- |
| @codemirror/state | 6.7.6 |
| @codemirror/view | 6.43.15 |
| @codemirror/commands | 6.11.1 |
| @codemirror/language | 6.13.1 |
| @codemirror/autocomplete | 6.20.4 (`closeBrackets` only) |
| @codemirror/search | 6.7.2 |
| and what they use | @codemirror/streamparser 6.0.0, @lezer/common 1.5.5, @lezer/highlight 1.2.5, @lezer/lr 1.4.12, style-mod 4.1.4, w3c-keyname 2.2.8, crelt 1.0.7, @marijn/find-cluster-break 1.0.4 |

Each version is the newest that was at least two weeks old when it was taken (2026-11-26);
`package.json` pins them (and, with `overrides`, what they use), and `package-lock.json`
gives each tarball's URL and integrity. sha256 of the bundle:

    0e757e6a1c7cbe5e89c53bf21594e29c181f969db4e8d262b92fac4da4cd3a52

`LICENSE` is every bundled package's own licence file, unchanged, one after another.

To build it again (in an empty folder outside the repository):

    cp package.json package-lock.json cm-entry.js <folder>/ && cd <folder>
    npm ci
    ./node_modules/.bin/esbuild cm-entry.js --bundle --minify --format=iife \
        --global-name=CM --target=es2020 --legal-comments=none --outfile=codemirror.min.js

(esbuild 0.28.2.) Compiled into graph-web and served from `/vendor/`; running the REPL
needs neither npm nor a CDN.
