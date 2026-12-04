/** One bounded visual/interaction pass. Real Svelte UI; synthetic IPC fixture, no native capture. */
import { chromium } from '@playwright/test';
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import path from 'node:path';

const origin = process.env.INDUSTRIAL_PREVIEW_URL ?? 'http://127.0.0.1:5184';
const out = process.env.INDUSTRIAL_SHOTS ?? '/home/hermes/.hermes/cache/scratch/voxsten-industrial';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH ?? '/home/hermes/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome',
  headless: true, args: ['--no-sandbox', '--autoplay-policy=no-user-gesture-required']
});
const previous = process.env.INDUSTRIAL_RESUME === '1' ? JSON.parse(readFileSync(path.join(out,'manifest.json'),'utf8')) : null;
const results = previous ?? { fixture: 'synthetic desktop IPC; no real native audio capture', shots: [], checks: [], errors: [] };
if (previous) { results.harnessIssues = [...(results.harnessIssues ?? []), ...results.errors]; results.errors = []; }
const check = (name, value, details) => {
  const record={name,pass:Boolean(value),details}; const index=results.checks.findIndex(c=>c.name===name);
  if(index < 0) results.checks.push(record); else results.checks[index]=record;
};
const loc = (page, re) => page.locator('.app-rail .rail-nav').getByRole('button', { name: re });
async function ready(page) { await page.locator('.app-rail').waitFor(); await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(250); }
async function layout(page, label) {
  const metrics = await page.evaluate(() => {
    const main = document.querySelector('main');
    const bar = document.querySelector('[data-testid="capture-bar"]');
    const b = bar?.getBoundingClientRect();
    const top = document.querySelector('.topbar')?.getBoundingClientRect();
    return { width: innerWidth, doc: document.documentElement.scrollWidth, body: document.body.scrollWidth,
      main: main ? [main.clientWidth, main.scrollWidth] : null,
      bar: b ? { x:b.x, y:b.y, width:b.width, height:b.height, bottom:b.bottom } : null,
      topBottom: top?.bottom };
  });
  check(`${label}: no document overflow`, metrics.doc <= metrics.width + 1 && metrics.body <= metrics.width + 1, metrics);
  if (metrics.main) check(`${label}: no main overflow`, metrics.main[1] <= metrics.main[0] + 1, metrics.main);
  check(`${label}: recording bar visible`, metrics.bar && metrics.bar.width > 0 && metrics.bar.x >= 0 && metrics.bar.x + metrics.bar.width <= metrics.width + 1 && metrics.bar.bottom <= metrics.topBottom + 1, metrics.bar);
}
async function shot(page, group, title, crop) {
  if(previous && results.shots.some(s=>s.group===group && s.title===title)) return;
  await page.waitForTimeout(160);
  await layout(page, `${group}/${title}`);
  const filename = `${group}-${title}.png`;
  if (crop) await page.getByTestId('capture-bar').screenshot({ path:path.join(out,filename), animations:'disabled' });
  else await page.screenshot({ path:path.join(out,filename), animations:'disabled' });
  results.shots.push({ group, title, filename, crop:Boolean(crop) });
  writeFileSync(path.join(out,'manifest.json'), JSON.stringify(results,null,2));
}
async function fresh(theme, locale='ru', width=1440) {
  const ctx=await browser.newContext({ viewport:{width,height:width < 700 ? 844 : 960}, reducedMotion:'reduce' });
  const page=await ctx.newPage();
  page.on('pageerror', e => results.errors.push({ theme,locale,width,error:e.message }));
  await page.goto(`${origin}/?locale=${locale}&theme=${theme}`);
  await ready(page);
  return { ctx,page };
}
async function screens(theme, width=1440) {
  const {ctx,page}=await fresh(theme,'ru',width);
  const group=width < 700 ? `narrow-${theme}` : theme;
  await shot(page,group,'01-home');
  await page.getByTestId('capture-bar').getByRole('button',{name:'Параметры записи'}).click();
  await page.getByRole('dialog',{name:'Параметры записи'}).waitFor();
  await shot(page,group,'08-options');
  await page.keyboard.press('Escape');
  await loc(page,/^История$/).click();
  await page.getByTestId('library-recording').first().waitFor();
  await shot(page,group,'02-history');
  if(width > 700) {
    await page.locator('.selectable-recording > input[type="checkbox"]').nth(0).check();
    await page.locator('.selectable-recording > input[type="checkbox"]').nth(1).check();
    await page.getByRole('button',{name:/Удалить выбранные/}).click();
    const dialog=page.locator('.modal[role="dialog"]'); await dialog.waitFor();
    check(`${theme}: one bulk confirmation`,await dialog.count()===1);
    await shot(page,`${theme}-dialogs`,'delete-dialog');
    await dialog.locator('.modal-actions button.ghost').click();
    await page.getByRole('button',{name:'Снять выбор',exact:true}).click();
  }
  await page.getByTestId('library-recording').first().click();
  await page.locator('.transcript .segment').first().waitFor();
  await shot(page,group,'03-transcript');
  if(width > 700) {
    const player=page.getByRole('group',{name:'Аудиоплеер',exact:true});
    const audio=page.locator('audio');
    await page.waitForFunction(()=>document.querySelector('audio')?.readyState >= 1);
    await page.locator('.transcript .seg-play').first().click();
    await page.waitForTimeout(180);
    check(`${theme}: actual fixture audio playback`,await audio.evaluate(el=>!el.paused && el.currentTime > 0));
    await audio.evaluate(el=>el.pause());
    check(`${theme}: custom player visible`,await player.isVisible());
  }
  await loc(page,/^Сравнение$/).click();
  await page.locator('.compare-picker select').selectOption({index:1});
  await page.locator('.compare .report .run').first().waitFor();
  await shot(page,group,'04-compare');
  await loc(page,/^Модели$/).click();
  await page.locator('.settings-workspace').waitFor();
  await shot(page,group,'05-models');
  await loc(page,/^Среда выполнения$/).click();
  await page.waitForTimeout(300);
  await shot(page,group,'06-runtime');
  await page.locator('.rail-settings').click();
  const appearance=page.locator('.settings-workspace').getByRole('button',{name:'Оформление',exact:true});
  if(await appearance.count()) await appearance.click();
  await shot(page,group,'07-settings');
  const unknown=await page.evaluate(()=>window.__reforged_unknown ?? []);
  check(`${group}: no unknown IPC`,unknown.length===0,unknown);
  await ctx.close();
}
async function states(theme, width=1440) {
  const {ctx,page}=await fresh(theme,'ru',width);
  const bar=page.getByTestId('capture-bar');
  const group=width < 700 ? `narrow-${theme}-states` : `${theme}-states`;
  await shot(page,group,'01-idle',true);
  await bar.getByRole('button',{name:'Записать',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('[data-testid="capture-bar"]')?.dataset.state==='recording');
  await page.waitForTimeout(1200);
  const rect=await bar.boundingBox();
  await shot(page,group,'02-recording',true);
  await bar.getByRole('button',{name:'Пауза',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('[data-testid="capture-bar"]')?.dataset.state==='paused');
  await page.waitForTimeout(1200);
  check(`${theme}: pause survives status polling`,await bar.getAttribute('data-state')==='paused');
  const paused=await bar.boundingBox();
  check(`${group}: stable recording/paused layout`,rect.height===paused.height && rect.y===paused.y,{rect,paused});
  if(width < 700) {
    const stop=await bar.locator('button.stop').boundingBox();
    check(`${group}: touch-sized stop`,stop?.width >= 44 && stop?.height >= 44,stop);
  }
  await shot(page,group,'03-paused',true);
  await bar.locator('button.pause').click();
  await bar.getByRole('button',{name:'Остановить запись',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('[data-testid="capture-bar"]')?.dataset.state==='finalizing');
  await shot(page,group,'04-finalizing',true);
  await page.evaluate(()=>window.__reforged_live.settle());
  await ctx.close();
}
async function english() {
  const {ctx,page}=await fresh('light','en',390);
  await shot(page,'english','home-390');
  check('EN locale',await page.locator('.home-workspace').getByRole('button',{name:'Start recording',exact:true}).isVisible());
  await loc(page,/^Library$/).click();
  check('EN library',await page.getByTestId('library-recording').count()===3);
  await shot(page,'english','history-390');
  await ctx.close();
}
async function contact(group) {
  const shots=results.shots.filter(s=>s.group===group).sort((a,b)=>a.title.localeCompare(b.title));
  if(!shots.length)return;
  const narrow=group.startsWith('narrow') || group==='english';
  const crops=group.endsWith('states');
  const cols=crops?1:narrow?4:2;
  const tile=crops?(narrow?480:1280):narrow?330:640;
  const page=await browser.newPage({viewport:{width:cols*tile+32,height:900},deviceScaleFactor:1});
  const cards=shots.map(s=>`<section><h2>${s.title}</h2><img src="data:image/png;base64,${readFileSync(path.join(out,s.filename)).toString('base64')}"></section>`).join('');
  await page.setContent(`<html><head><style>*{box-sizing:border-box}body{margin:0;padding:16px;background:#202020;color:#eeeeee;font:13px Arial}h1{font-size:20px;margin:0 0 6px}p{color:#b0b0b0;margin:0 0 16px}article{display:grid;grid-template-columns:repeat(${cols},${tile-8}px);gap:8px}section{margin:0;background:#141414;border:1px solid #444;border-radius:4px;overflow:hidden}h2{font:12px Consolas,monospace;margin:0;padding:10px 12px;color:#e9afbf}img{display:block;width:100%;height:auto;${crops?'min-height:60px;object-fit:contain;':''}}</style></head><body><h1>VØXSTEN / Industrial Editorial / ${group}</h1><p>Real frontend · synthetic desktop IPC fixture · not native capture</p><article>${cards}</article></body></html>`);
  await page.evaluate(()=>Promise.all([...document.images].map(im=>im.decode())));
  await page.screenshot({path:path.join(out,`contact-${group}.png`),fullPage:true});
  await page.close();
}
try {
  const groups=(process.env.INDUSTRIAL_CAPTURE_GROUPS ?? 'dark,dark-states,narrow-dark,narrow-dark-states,light,light-states,narrow-light,narrow-light-states,english').split(',');
  for(const g of groups) {
    try {
      if(g==='english')await english();
      else if(g.startsWith('narrow-') && g.endsWith('-states'))await states(g.replace('narrow-','').replace('-states',''),390);
      else if(g.endsWith('-states'))await states(g.replace('-states',''));
      else if(g.startsWith('narrow-'))await screens(g.replace('narrow-',''),390);
      else await screens(g);
    } catch(e) { results.errors.push({group:g,error:e.stack}); }
  }
} catch(e) { results.errors.push({error:e.stack}); }
finally {
  for(const g of new Set(results.shots.map(s=>s.group)))await contact(g);
  writeFileSync(path.join(out,'manifest.json'),JSON.stringify(results,null,2));
  console.log(JSON.stringify({out,shots:results.shots.length,checks:results.checks.length,failed:results.checks.filter(c=>!c.pass),errors:results.errors},null,2));
  await browser.close();
  if(results.errors.length || results.checks.some(c=>!c.pass))process.exitCode=1;
}
