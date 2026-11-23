Dockview 8.8.3 (`dockview-core`, MIT, no dependencies)
https://github.com/dockview/dockview

Source: https://registry.npmjs.org/dockview-core/-/dockview-core-8.8.3.tgz
(released 2026-10-30), sha256 of the tarball:

    8800cf3eb490e761c7b4bf710645dbe659f406a801b5f06f49be33e9fb73201c

`dockview-core.min.js` is the package's `dist/dockview-core.min.js`, unchanged: a UMD
bundle that defines `window["dockview-core"]` and puts its own styles (the docking, the
tabs, the drop targets, the themes) into the page when it is loaded. sha256:

    e4b6a433d5af93cef6bfcb456906844d1fc048679979dd2f540bce68b8488f55

`LICENSE.md` is the package's `LICENCE.md`, unchanged.

To update: take a release at least two weeks old, copy the same two files, and write the
new version and checksums here. Compiled into graph-web and served from `/vendor/`;
running the REPL needs neither npm nor a CDN.
