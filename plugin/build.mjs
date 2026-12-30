import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import esbuild from 'esbuild';

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const DIST_DIR = path.join(ROOT, 'dist');
const OUT_HTML = path.join(DIST_DIR, 'app.html');

fs.mkdirSync(DIST_DIR, { recursive: true });

const css = fs.readFileSync(path.join(ROOT, 'src', 'styles.css'), 'utf8');
const result = await esbuild.build({
  entryPoints: [path.join(ROOT, 'src', 'app.js')],
  bundle: true,
  format: 'esm',
  minify: true,
  write: false,
  target: ['es2022'],
  platform: 'browser',
});

const js = result.outputFiles[0].text;
// Prevent accidental </script> termination inside bundled code
const safeJs = js.replace(/<\/script/gi, '<\\/script');

const html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Token &amp; Cost Dashboard</title>
  <style>${css}</style>
</head>
<body>
  <div id="app"></div>
  <script type="module">${safeJs}</script>
</body>
</html>
`;

fs.writeFileSync(OUT_HTML, html, 'utf8');
console.log(`Built ${OUT_HTML} (${Buffer.byteLength(html, 'utf8')} bytes)`);
