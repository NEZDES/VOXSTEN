import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, expect, it, vi } from 'vitest';
import AsrCompare from './AsrCompare.svelte';

const { invoke, save, writeTextFile } = vi.hoisted(() => ({
	invoke: vi.fn(), save: vi.fn(), writeTextFile: vi.fn()
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save }));
vi.mock('@tauri-apps/plugin-fs', () => ({ writeTextFile }));

afterEach(() => { cleanup(); vi.resetAllMocks(); });

function showSavedComparison() {
	invoke.mockImplementation((cmd: string) => Promise.resolve(cmd === 'list_asr_models' ? { variants: [
		{ id: 'int8', precision: 'int8', installed: true }, { id: 'fp32', precision: 'fp32', installed: true }
	] } : { audio_seconds: 9, runs: [
		{ variant_id: 'int8', provider: 'CPU', load_seconds: 3, process_seconds: 1, transcript: 'Quick draft.' },
		{ variant_id: 'fp32', provider: 'CPU', load_seconds: 6, process_seconds: 2, transcript: 'Preferred wording.' }
	] }));
	render(AsrCompare, { id: 'example', name: 'speech.wav', locale: 'en', blocked: false, onclose: vi.fn(), onbusy: vi.fn() });
}

it('exports the chosen result as text without editing the original transcript', async () => {
	showSavedComparison();
	save.mockResolvedValue('C:/exports/preferred.txt');
	const cards = await screen.findAllByRole('article');
	await fireEvent.click(within(cards[1]).getByRole('button', { name: 'Save text' }));
	expect(writeTextFile).toHaveBeenCalledExactlyOnceWith('C:/exports/preferred.txt', 'Preferred wording.');
	expect(invoke.mock.calls.map(([command]) => command)).toEqual(['list_asr_models', 'load_asr_comparison']);
});

it('does not write a file when the save dialog is dismissed', async () => {
	showSavedComparison();
	save.mockResolvedValue(null);
	const cards = await screen.findAllByRole('article');
	await fireEvent.click(within(cards[0]).getByRole('button', { name: 'Save text' }));
	expect(save).toHaveBeenCalledOnce();
	expect(writeTextFile).not.toHaveBeenCalled();
});

it('keeps technical metrics collapsed by default without hiding the transcripts', async () => {
	showSavedComparison();
	const cards = await screen.findAllByRole('article');
	const board = document.querySelector<HTMLDetailsElement>('details.metric-board')!;
	expect(board).not.toHaveAttribute('open');
	for (const card of cards) {
		expect(card.querySelector('details.channel-technical')).not.toHaveAttribute('open');
		expect(card.querySelector('.transcript')).toBeVisible();
	}
	// jsdom does not implement a browser's native details-toggle action.
	board.open = true;
	expect(within(board).getByRole('table')).toBeVisible();
});
