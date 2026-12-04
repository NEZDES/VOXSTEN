import { defineConfig } from '@playwright/test';

// Bounded screenshot/verification harness for the recording UX reforging.
// Single worker, no retries: the fixture is stateful (one window.__reforged_live
// per page) and state transitions are driven in one deterministic run.
const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? 'http://127.0.0.1:4173';

export default defineConfig({
	testDir: './tests/web/recording-ux',
	fullyParallel: false,
	workers: 1,
	retries: 0,
	forbidOnly: !!process.env.CI,
	reporter: [['list']],
	timeout: 120_000,
	expect: { timeout: 15_000 },
	outputDir: 'test-results/recording-ux',
	use: {
		channel: process.env.PLAYWRIGHT_CHANNEL || undefined,
		baseURL,
		viewport: { width: 1440, height: 960 },
		trace: 'retain-on-failure',
		screenshot: 'only-on-failure'
	},
	webServer: {
		command: `npm run dev -- --host 127.0.0.1 --port 4173 --strictPort`,
		url: baseURL,
		reuseExistingServer: false,
		timeout: 120_000
	}
});
