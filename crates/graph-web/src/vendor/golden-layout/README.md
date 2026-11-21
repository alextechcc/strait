Golden Layout 2.6.0 (MIT)
https://github.com/golden-layout/golden-layout

Source: https://registry.npmjs.org/golden-layout/-/golden-layout-2.6.0.tgz

`base.css`, `light.css` and `dark.css` are copied from the package's
`dist/css/goldenlayout-base.css` and `dist/css/themes/goldenlayout-{light,dark}-theme.css`.
Theme PNG icons from `dist/img` are embedded as data URLs so the styles need no
additional image routes. `LICENSE` is the package's license, unchanged.

The browser bundle is generated from the package's ES module entry point using
esbuild 0.28.2 (no runtime dependencies):

    esbuild package/dist/esm/index.js --bundle --minify --format=iife \
      --global-name=goldenLayout --outfile=golden-layout.min.js

All assets are compiled into graph-web and served locally; running the REPL
requires neither npm nor a CDN.
