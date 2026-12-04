import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import RecordingOptionsPopover from './RecordingOptionsPopover.svelte';

const callbacks = {
	onSource: vi.fn(),
	onMicrophone: vi.fn(),
	onMicGain: vi.fn(),
	onArchiveFormat: vi.fn(),
	onApplication: vi.fn(),
	onRefreshApps: vi.fn(),
	onSearch: vi.fn(),
	onShowAllApps: vi.fn(),
	onclose: vi.fn()
};

const props = {
	locale: 'ru' as const,
	open: true,
	locked: false,
	source: 'microphone',
	microphone: 'Mic',
	microphones: ['Mic', 'Line'],
	micGain: 1,
	archiveFormat: 'ogg',
	appSupported: true,
	apps: [{ value: '42', label: 'Zoom' }],
	application: '',
	appsLoading: false,
	applicationSearch: '',
	showAllApps: false,
	...callbacks
};

afterEach(() => {
	cleanup();
	for (const callback of Object.values(callbacks)) callback.mockReset();
});

describe('RecordingOptionsPopover', () => {
	it('renders the recording options dialog with the mic fields for a mic source', () => {
		render(RecordingOptionsPopover, props);
		const dialog = screen.getByRole('dialog', { name: 'Параметры записи' });
		expect(dialog).toHaveAttribute('id', 'recording-options-popover');
		expect(screen.getByLabelText('Тип источника')).toBeInTheDocument();
		expect(screen.getByLabelText('Микрофон')).toBeInTheDocument();
		expect(screen.getByLabelText('Усиление микрофона')).toBeInTheDocument();
		expect(screen.queryByLabelText('Приложение')).not.toBeInTheDocument();
	});

	it('hides mic fields for a system-only source', () => {
		render(RecordingOptionsPopover, { ...props, source: 'system' });
		expect(screen.queryByLabelText('Микрофон')).not.toBeInTheDocument();
		expect(screen.queryByLabelText('Приложение')).not.toBeInTheDocument();
	});

	it('shows the application picker and mic fields for application + microphone capture', () => {
		render(RecordingOptionsPopover, { ...props, source: 'application_and_microphone' });
		expect(screen.getByLabelText('Приложение')).toBeInTheDocument();
		expect(screen.getByLabelText('Микрофон')).toBeInTheDocument();
		expect(screen.getByText('Zoom')).toBeInTheDocument();
		expect(
			screen.getByText(/Системный звук не подменяет приложение/)
		).toBeInTheDocument();
	});

	it('reports controlled field changes to the parent', async () => {
		render(RecordingOptionsPopover, props);
		await fireEvent.change(screen.getByLabelText('Тип источника'), { target: { value: 'system_and_microphone' } });
		expect(callbacks.onSource).toHaveBeenCalledWith('system_and_microphone');
		await fireEvent.change(screen.getByLabelText('Формат записи'), { target: { value: 'wav' } });
		expect(callbacks.onArchiveFormat).toHaveBeenCalledWith('wav');
		await fireEvent.change(screen.getByLabelText('Микрофон'), { target: { value: 'Line' } });
		expect(callbacks.onMicrophone).toHaveBeenCalledWith('Line');
	});

	it('disables every field while locked', () => {
		render(RecordingOptionsPopover, { ...props, locked: true });
		expect(screen.getByLabelText('Тип источника')).toBeDisabled();
		expect(screen.getByLabelText('Микрофон')).toBeDisabled();
		expect(screen.getByLabelText('Усиление микрофона')).toBeDisabled();
		expect(screen.getByLabelText('Формат записи')).toBeDisabled();
	});

	it('dismisses on Escape', async () => {
		render(RecordingOptionsPopover, props);
		await fireEvent.keyDown(document, { key: 'Escape' });
		expect(callbacks.onclose).toHaveBeenCalledTimes(1);
	});
});