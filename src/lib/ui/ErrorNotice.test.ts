import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, expect, it } from 'vitest';
import ErrorNotice from './ErrorNotice.svelte';

afterEach(cleanup);
it('keeps long technical errors in closed diagnostics, with a short localized message', () => {
	const error = 'CUDAExecutionProvider failure\nLoadLibrary C:\\runtime\\cudnn64_9.dll\nStack backtrace: 0xDEADBEEF';
	render(ErrorNotice, { error, locale: 'ru' });
	expect(screen.getByText('Не удалось выполнить действие.')).toBeInTheDocument();
	const detail = screen.getByText(/0xDEADBEEF/);
	expect(detail.closest('details')).not.toHaveAttribute('open');
	expect(detail.textContent).toBe(error);
});
it('keeps a short actionable message in the requested language', () => {
	render(ErrorNotice, { error: 'Select a microphone first.', locale: 'en' });
	expect(screen.getByText('Select a microphone first.', { selector: 'span' })).toBeInTheDocument();
	expect(screen.queryByText('Technical details')).not.toBeInTheDocument();
});
