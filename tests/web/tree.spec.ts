import { expect, test } from '@playwright/test';
import { openLibraryTree } from './reforged/legacy-ui';

test('tree expands, collapses, renames on double click and moves records by drag', async ({ page }) => {
	await page.goto('/');
	await page.evaluate(async () => {
		const s = await import('/src/lib/browser-storage.ts');
		await s.putBrowserRecording({ id: 'tree-audio', name: 'Audio', created_ms: 1, duration_seconds: 1 });
		await s.saveBrowserOrganization([
			{ id: 'tree-folder', kind: 'folder', parent_id: null, name: 'Folder', position: 0 },
			{ id: 'tree-audio', kind: 'recording', parent_id: 'tree-folder', name: 'Audio', position: 0 }
		]);
	});
	await page.reload();
	await openLibraryTree(page);
	await page.getByRole('button', { name: 'Expand folder' }).click();
	await expect(page.getByTestId('recording-item')).toBeVisible();
	await page.getByRole('button', { name: 'Collapse folder' }).click();
	await expect(page.getByTestId('recording-item')).toHaveCount(0);
	await page.getByRole('button', { name: 'Expand folder' }).click();
	await page.getByRole('button', { name: '📁 Folder', exact: true }).dblclick();
	await page.getByRole('textbox', { name: 'Folder name' }).fill('Renamed');
	await page.getByRole('textbox', { name: 'Folder name' }).press('Enter');
	await expect(page.getByRole('button', { name: '📁 Renamed', exact: true })).toBeVisible();
	await page.getByTestId('recording-item').dragTo(page.getByRole('tree', { name: /Записи и папки|Recordings and folders/ }));
	await expect.poll(() => page.evaluate(async () => {
		const { loadBrowserOrganization } = await import('/src/lib/browser-storage.ts');
		return (await loadBrowserOrganization()).find((node) => node.id === 'tree-audio')?.parent_id;
	})).toBeNull();
	await page.getByRole('button', { name: 'Создать папку' }).waitFor();
	const trash = page.getByRole('button', { name: 'Удалить папку' });
	await page.getByRole('button', { name: '📁 Renamed', exact: true }).hover();
	await expect(trash).toBeVisible();
	await trash.click();
	await page.getByRole('dialog').getByRole('button', { name: 'Удалить', exact: true }).click();
	await expect(page.getByRole('button', { name: '📁 Renamed', exact: true })).toHaveCount(0);
	await expect(page.getByTestId('recording-item')).toBeVisible();
});

test('pointer drag moves folders and recordings into a folder without native HTML drag', async ({ page }) => {
	await page.goto('/');
	await page.evaluate(async () => {
		const s = await import('/src/lib/browser-storage.ts');
		await s.putBrowserRecording({ id: 'pointer-audio', name: 'Pointer audio', created_ms: 1, duration_seconds: 1 });
		await s.saveBrowserOrganization([
			{ id: 'pointer-target', kind: 'folder', parent_id: null, name: 'Target', position: 0 },
			{ id: 'pointer-folder', kind: 'folder', parent_id: null, name: 'Source folder', position: 1 },
			{ id: 'pointer-audio', kind: 'recording', parent_id: null, name: 'Pointer audio', position: 2 }
		]);
	});
	await page.reload();
	await openLibraryTree(page);
	const move = async (id: string) => {
		const source = page.locator(`[data-tree-id="${id}"]`);
		await source.waitFor();
		const sourceBox = await source.boundingBox();
		const targetBox = await page.locator('[data-tree-id="pointer-target"]').boundingBox();
		expect(sourceBox).not.toBeNull();
		expect(targetBox).not.toBeNull();
		await page.mouse.move(sourceBox!.x + sourceBox!.width / 2, sourceBox!.y + sourceBox!.height / 2);
		await page.mouse.down();
		await page.mouse.move(targetBox!.x + targetBox!.width / 2, targetBox!.y + targetBox!.height / 2, { steps: 8 });
		await page.mouse.up();
		await expect.poll(() => page.evaluate(async (nodeId) => {
			const { loadBrowserOrganization } = await import('/src/lib/browser-storage.ts');
			return (await loadBrowserOrganization()).find((node) => node.id === nodeId)?.parent_id;
		}, id)).toBe('pointer-target');
	};
	await move('pointer-folder');
	await move('pointer-audio');
});
