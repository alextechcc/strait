Cytoscape.js 3.34.4 (MIT)
https://js.cytoscape.org/ · https://github.com/cytoscape/cytoscape.js

Source: https://registry.npmjs.org/cytoscape/-/cytoscape-3.34.4.tgz
(sha256 0d02363d99d805ce8d91fdecab7b2a8cb91ee280d67f309ce44c161d117b4679)

`cytoscape.min.js` is the package's `dist/cytoscape.min.js` (UMD, sets the global
`cytoscape`), unchanged. `LICENSE` is the package's license, unchanged.

It draws the Visualizer panel's graph (zoom, pan, touch); the positions come from ELK
(`../elkjs`). To update: download the new tarball, copy the same two files, and change
the version here and in the `?v=` of the `<script>` in `page2.html`.

Compiled into graph-web and served at `/vendor/cytoscape/`; no npm or CDN at run time.
