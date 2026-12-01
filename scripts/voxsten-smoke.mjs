// For a disposable Windows profile only, launched by test-voxsten-windows.ps1.
import { chromium } from '@playwright/test';
import assert from 'node:assert/strict';
import { resolve, dirname, basename } from 'node:path';
import { readFile } from 'node:fs/promises';

const [mode, root, output] = process.argv.slice(2);
assert(['new', 'continuity'].includes(mode) && root && output);
const browser = await chromium.connectOverCDP('http://127.0.0.1:49317', { timeout: 15000 });
try {
  const page = browser.contexts()[0].pages()[0];
  assert(page, 'No desktop WebView');
  await page.getByText('VØXSTEN', { exact: true }).first().waitFor({ timeout: 20000 });
  assert.equal(await page.title(), 'VØXSTEN');
  const invoke = (name, args = {}) => page.evaluate(([name, args]) => window.__TAURI_INTERNALS__.invoke(name, args), [name, args]);
  const models = await invoke('model_directory');
  assert.equal(resolve(models).toLowerCase(), resolve(root, 'models').toLowerCase());
  assert((await invoke('model_status')).installed, 'Pinned cache was not recognized');
  const history = await invoke('list_history');
  if (mode === 'continuity') {
    assert.equal(history.length, 1);
    assert.equal(history[0].source_filename, 'besarab-clean.wav');
    assert.equal(history[0].status, 'completed');
    const saved = JSON.parse(await readFile(resolve(output, 'backend-settings.json'), 'utf8'));
    assert.deepEqual(await invoke('get_workstation_settings'), saved);
    assert.equal(await page.evaluate(() => localStorage.getItem('theme')), 'dark');
    await page.screenshot({ path: resolve(output, 'migration-home.png'), animations: 'disabled' });
    console.log('VØXTRACE profile continuity: same completed history, workstation settings, model cache and WebView theme.');
  } else {
    assert.deepEqual(history, [], 'Refusing to use a non-empty profile');
    await page.getByLabel('Тема', { exact: true }).click();
    await page.getByRole('button', { name: /Тёмная/ }).click();
    assert.equal(await page.locator('body').getAttribute('data-theme'), 'dark');
    await page.screenshot({ path: resolve(output, 'desktop-home.png'), animations: 'disabled' });
    const [record] = await invoke('enqueue_files', { paths: [resolve('tests/fixtures/besarab-clean.wav')] });
    await invoke('start_transcription', { id: record.id });
    const deadline = Date.now() + 150000;
    for (;;) {
      const item = (await invoke('list_history')).find(entry => entry.id === record.id);
      if (item?.status === 'completed') break;
      if (item?.status === 'failed' || Date.now() >= deadline) throw Error(`Native ASR: ${item?.status}; ${item?.error ?? ''}`);
      await new Promise(r => setTimeout(r, 800));
    }
    const outputFile = resolve(output, 'fixture-transcript.txt');
    await invoke('save_export', { id: record.id, format: 'txt', path: outputFile });
    assert.match((await readFile(outputFile, 'utf8')).toLowerCase(), /меня зовут/);
    const { writeFile } = await import('node:fs/promises');
    await writeFile(resolve(output, 'backend-settings.json'), JSON.stringify(await invoke('get_workstation_settings')));
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.getByRole('button', { name: 'История', exact: true }).first().click();
    await page.getByTestId('recording-item').filter({ hasText: 'besarab-clean.wav' }).click();
    await page.getByRole('button', { name: 'besarab-clean.wav' }).last().waitFor();
    await page.screenshot({ path: resolve(output, 'desktop-transcript.png'), animations: 'disabled' });
    await page.getByRole('button', { name: /^(Сравнить модели|Compare models)$/ }).first().click();
    await page.getByRole('heading', { name: /Сравнение моделей|Compare models/ }).last().waitFor();
    await page.getByRole('button', { name: 'Настройки', exact: true }).first().click();
    await page.getByRole('dialog').waitFor();
    await page.screenshot({ path: resolve(output, 'desktop-settings.png'), animations: 'disabled' });
    console.log(`Native startup, pinned model, file transcription, TXT export, History, Compare and Settings: ${basename(root)}. Download not tested.`);
  }
} finally {
  await browser.close();
}
