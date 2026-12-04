import { defineConfig } from '@playwright/test';

// Port is overridable so parallel worktrees/suites don't fight over 4173.
const port = process.env.PLAYWRIGHT_PORT || '4173';
const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? `http://127.0.0.1:${port}`;

export default defineConfig({
	testDir: './tests/web',
	testIgnore: ['**/reforged/**'],
	fullyParallel: false,
	forbidOnly: !!process.env.CI,
	retries: 0,
	reporter: [['list']],
	use: {
		// Optional installed Chromium-family browser; CI defaults to Playwright Chromium.
		channel: process.env.PLAYWRIGHT_CHANNEL || undefined,
		baseURL,
		trace: 'retain-on-failure',
		screenshot: 'only-on-failure'
	},
	webServer: {
		command: `npm run dev -- --host 127.0.0.1 --port ${port} --strictPort`,
		url: baseURL,
		reuseExistingServer: false
	}
});
