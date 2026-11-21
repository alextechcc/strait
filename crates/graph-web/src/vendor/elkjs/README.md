elkjs 0.12.0 (EPL-2.0 OR GPL-3.0-or-later)
https://github.com/kieler/elkjs · Eclipse Layout Kernel: https://eclipse.dev/elk/

Source: https://registry.npmjs.org/elkjs/-/elkjs-0.12.0.tgz
(sha256 c1d7719723e020b10724e3ccbc935696a2884f1e78d361cdd03766309e8e8e2a)

`elk-api.js` (the small front, global `ELK`) and `elk-worker.min.js` (the layout
algorithms, run in a Web Worker so a large layout never blocks the page) are the
package's `lib/` files, unchanged. `LICENSE.md` is the package's license, unchanged.
They are distributed as the package publishes them, unmodified, under EPL-2.0; the
source is at the URLs above.

The Visualizer uses ELK's `layered` algorithm (Sugiyama-style: layers, crossing
minimisation, node placement, orthogonal or spline edges) for the dataflow graph. To
update: download the new tarball, copy the same three files, and change the version
here and in the `?v=` of the URLs in `page2.html`.

Compiled into graph-web and served at `/vendor/elkjs/`; no npm or CDN at run time.
