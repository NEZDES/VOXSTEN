import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import SummaryLogsDialog from './SummaryLogsDialog.svelte';

afterEach(cleanup);
describe('summary reasoning privacy', () => {
 it('shows provider reasoning only on request and excludes it from diagnostic export', async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  render(SummaryLogsDialog, { locale: 'en', operation: 'QA', metrics: null, logs: [], reasoning: 'Sensitive source quotation', onclose: () => {} });
  const disclosure = screen.getByText('Model reasoning — this operation only').closest('details');
  expect(disclosure?.open).toBe(false);
  await fireEvent.click(screen.getByRole('button', { name: 'Copy diagnostics' }));
  expect(writeText).toHaveBeenCalledOnce();
  expect(writeText.mock.calls[0][0]).not.toContain('Sensitive source quotation');
  vi.unstubAllGlobals();
 });
});
