/**
 * Interactive recording-UX preview at http://0.0.0.0:5184
 *
 * Runs the REAL SvelteKit/Vite dev app behind a tiny raw HTTP front server.
 * The only substitution is the existing synthetic DESKTOP IPC fixture
 * (tests/web/reforged/mock-tauri.ts), executed in the browser before app code.
 * SYNTHETIC FRONTEND preview: no real native audio is captured. NOT a mock
 * replacement UI — every control is a production Svelte component driven by
 * deterministic IPC data.
 *
 * How it works:
 *   1. transformWithOxc transpiles the fixture TS -> JS (data URL import).
 *   2. A fake Page adapter collects installReforgedMock()'s self-contained
 *      addInitScript function + its audio page.route() call.
 *   3. A raw http.Server serves `/` by fetching the real Vite dev HTML from
 *      the internal Vite server and injecting the fixture init before </head>.
 *      SvelteKit blocks third-party transformIndexHtml plugins, so injection is
 *      done at the HTTP layer instead. All other paths proxy to Vite.
 *   4. ?locale=ru|en&theme=dark|light writes localStorage before the fixture
 *      runs. The deterministic fixture WAV is served at /__reforged_audio/*.
 *
 * No production source, routes, imports or test seams are modified.
 */
import { createServer, transformWithOxc } from 'vite';
import http from 'node:http';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PORT = Number(process.env.RECORDING_UX_PREVIEW_PORT ?? 5184);
const HOST = '0.0.0.0';
const INTERNAL_PORT = PORT + 1000;

const fixture = await import(
	`data:text/javascript;base64,${Buffer.from(
		(await transformWithOxc(readFileSync(path.join(ROOT, 'tests/web/reforged/mock-tauri.ts'), 'utf8'), 'mock-tauri.ts')).code
	).toString('base64')}`
);

// Collect the fixture's self-contained addInitScript function through a
// minimal fake Page — no Playwright browser needed in this process.
const initScripts = [];
const routeHandlers = [];
const fakePage = {
	addInitScript(script, arg) { initScripts.push({ script, arg }); return Promise.resolve(); },
	route(pattern, handler) { routeHandlers.push({ pattern, handler }); return Promise.resolve(); }
};
async function installFixture(opts) {
	initScripts.length = 0;
	routeHandlers.length = 0;
	await fixture.installReforgedMock(fakePage, opts);
	await fixture.routeFixtureAudio(fakePage);
	if (initScripts.length !== 1) throw new Error(`Expected 1 init script from fixture, got ${initScripts.length}`);
	if (routeHandlers.length !== 1) throw new Error(`Expected 1 route from fixture, got ${routeHandlers.length}`);
	return initScripts[0];
}

let fixtureCtx = await installFixture({ locale: 'ru', theme: 'dark' });
let bootstrapArgs = { locale: 'ru', theme: 'dark' };
const wav = fixture.fixtureWav();

const vite = await createServer({
	configFile: path.join(ROOT, 'vite.config.ts'),
	root: ROOT,
	server: { host: '127.0.0.1', port: INTERNAL_PORT, strictPort: true }
});
await vite.listen();
const viteOrigin = `http://127.0.0.1:${INTERNAL_PORT}`;

function proxy(req, res) {
	const headers = { ...req.headers };
	delete headers.host;
	const upstream = http.request(viteOrigin + req.url, { method: req.method, headers }, (upstreamRes) => {
		res.writeHead(upstreamRes.statusCode ?? 502, upstreamRes.headers);
		upstreamRes.pipe(res);
	});
	upstream.on('error', (err) => {
		res.statusCode = 502;
		res.end(`[recording-ux] upstream error: ${err.message}`);
	});
	req.pipe(upstream);
}

const front = http.createServer(async (req, res) => {
	const url = new URL(req.url ?? '/', `http://${req.headers.host ?? 'localhost'}`);
	if (url.pathname.startsWith('/__reforged_audio/')) {
		const range = req.headers.range;
		let start = 0;
		let end = wav.length - 1;
		let status = 200;
		if (range) {
			const match = /bytes=(\d+)-(\d*)/.exec(range);
			if (match) { start = Number(match[1]); end = match[2] ? Number(match[2]) : end; status = 206; }
		}
		const slice = wav.subarray(start, end + 1);
		res.writeHead(status, {
			'content-type': 'audio/wav',
			'accept-ranges': 'bytes',
			'content-range': `bytes ${start}-${end}/${wav.length}`,
			'content-length': String(slice.length)
		});
		res.end(slice);
		return;
	}
	if (url.pathname === '/') {
		const locale = url.searchParams.get('locale');
		const theme = url.searchParams.get('theme');
		bootstrapArgs = { locale: locale === 'en' ? 'en' : 'ru', theme: theme === 'light' ? 'light' : 'dark' };
		fixtureCtx = await installFixture(bootstrapArgs);

		// Fetch the REAL dev app HTML, then rewrite relative asset URLs and the
		// SvelteKit dev base so the bootstrap loads at the front-server origin.
		const appResponse = await fetch(`${viteOrigin}/`);
		let html = await appResponse.text();
		html = html.replace(/(src|href)="\.\/(?!\/)/g, '$1="/');
		html = html.replace(/new URL\("\.\/",\s*location\)/g, 'new URL("/", location)');

		const { script, arg } = fixtureCtx;
		const escaped = JSON.stringify(arg ?? null).replace(/</g, '\\u003c');
		const preference = JSON.stringify(bootstrapArgs).replace(/</g, '\\u003c');
		const inline = [
			'<script>',
			`(function(){var p=${preference};try{if(!localStorage.getItem('voxsten-locale'))localStorage.setItem('voxsten-locale',p.locale);if(!localStorage.getItem('theme'))localStorage.setItem('theme',p.theme);}catch(e){}})();`,
			'</script>',
			'<script>',
			`try{(function(){var s=${script.toString()};var a=${escaped};s(a);})();}catch(e){console.error('[recording-ux] fixture init failed',e);}`,
			'</script>'
		].join('\n');
		html = html.replace('</head>', `${inline}\n</head>`);
		res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
		res.end(html);
		return;
	}
	proxy(req, res);
});

await new Promise((resolve) => front.listen(PORT, HOST, resolve));
console.log('[recording-ux] SYNTHETIC DESKTOP IPC FRONTEND preview (no real native audio)');
console.log(`[recording-ux] open http://localhost:${PORT}/?locale=ru&theme=dark`);
console.log('[recording-ux] options: ?locale=ru|en & ?theme=dark|light');
