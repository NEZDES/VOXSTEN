// Bounded adaptive/source acceptance: real frontend, synthetic desktop IPC.
import { chromium } from '@playwright/test';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import path from 'node:path';
const out=process.env.ADAPTIVE_SHOTS??'/home/hermes/.hermes/cache/scratch/voxsten-adaptive';mkdirSync(out,{recursive:true});
const browser=await chromium.launch({executablePath:'/home/hermes/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome',headless:true,args:['--no-sandbox']});
const result=process.env.ADAPTIVE_SOURCES_ONLY==='1'||process.env.ADAPTIVE_MOBILE_ONLY==='1'?JSON.parse(readFileSync(path.join(out,'manifest.json'),'utf8')):{fixture:'Real Svelte frontend; synthetic IPC, not native audio capture',shots:[],checks:[],errors:[]};
if(process.env.ADAPTIVE_MOBILE_ONLY==='1'){result.shots=result.shots.filter(s=>s.group!=='390x844-dpr1');result.checks=result.checks.filter(c=>!c.name.startsWith('390x844-dpr1'));}
if(process.env.ADAPTIVE_SOURCES_ONLY==='1'){result.harnessIssues=result.errors;result.errors=[];result.shots=result.shots.filter(s=>s.group!=='sources');result.checks=result.checks.filter(c=>!c.name.startsWith('microphone:')&&!c.name.startsWith('sources/'));}
function check(name,pass,details){result.checks.push({name,pass:!!pass,details})}
const origin='http://127.0.0.1:5184';
async function fresh(width,height,dpr=1,locale='ru',theme='dark'){
 const ctx=await browser.newContext({viewport:{width,height},deviceScaleFactor:dpr,reducedMotion:'reduce'});const page=await ctx.newPage();
 page.on('pageerror',e=>result.errors.push(e.message));await page.goto(`${origin}/?locale=${locale}&theme=${theme}`);await page.locator('.home-workspace').waitFor();await page.getByTestId('capture-bar').locator('button.record').waitFor({state:'visible'});await page.waitForFunction(()=>!document.querySelector('[data-testid="capture-bar"] button.record')?.disabled);await page.evaluate(()=>document.fonts.ready);return{ctx,page};
}
async function shot(page,group,name){
 if(name.startsWith('home')) await page.waitForFunction(()=>!document.querySelector('[data-testid="capture-bar"] button.record')?.disabled);
 await page.waitForTimeout(100);
 const m=await page.evaluate(()=>{const main=document.querySelector('main'),bar=document.querySelector('[data-testid="capture-bar"]'),b=bar.getBoundingClientRect();return{width:innerWidth,height:innerHeight,dpr:devicePixelRatio,doc:document.documentElement.scrollWidth,main:[main.clientWidth,main.scrollWidth],bar:{x:b.x,y:b.y,width:b.width,height:b.height,bottom:b.bottom},font:getComputedStyle(document.querySelector('.source-option strong')??main).fontSize,nav:getComputedStyle(document.querySelector('.app-rail')).width,meters:[...document.querySelectorAll('.signal-track')].map(e=>e.getBoundingClientRect().width),scale:document.documentElement.dataset.uiScale}});
 check(`${group}/${name}: no document overflow`,m.doc<=m.width+1,m);check(`${group}/${name}: no main overflow`,m.main[1]<=m.main[0]+1,m.main);check(`${group}/${name}: bounded meters`,m.meters.every(w=>w<=650),m.meters);
 const filename=`${group}-${name}.png`;await page.screenshot({path:path.join(out,filename),animations:'disabled'});result.shots.push({group,name,filename,metrics:m});writeFileSync(path.join(out,'manifest.json'),JSON.stringify(result,null,2));
}
async function matrix(width,height,dpr){const{ctx,page}=await fresh(width,height,dpr);const group=`${width}x${height}-dpr${dpr}`;
 for(const theme of ['dark','light']){await page.evaluate(theme=>{localStorage.setItem('theme',theme)},theme);await page.reload();await page.locator('.home-workspace').waitFor();await shot(page,group,`home-${theme}`);}
 await page.locator('.rail-settings').click();await page.locator('.settings-workspace').waitFor();await page.locator('.settings-workspace').getByRole('button',{name:'Оформление',exact:true}).click();await shot(page,group,'settings');
 const scale=page.getByRole('combobox',{name:'Масштаб',exact:true});check(`${group}: scale available`,await scale.count()===1);
 await scale.selectOption('150');await shot(page,group,'settings-150');await page.locator('.settings-workspace').getByRole('button',{name:'Сохранить',exact:true}).click();await page.reload();await page.locator('.home-workspace').waitFor();check(`${group}:150 persisted`,await page.evaluate(()=>localStorage.getItem('voxsten-ui-scale'))==='150');await shot(page,group,'home-150');
 await page.locator('.rail-settings').click();await scale.selectOption('100');await page.locator('.settings-workspace').getByRole('button',{name:'Отмена',exact:true}).click();check(`${group}:cancel restores150`,await page.evaluate(()=>document.documentElement.dataset.uiScale)==='150');
 await ctx.close();}
async function sources(){const{ctx,page}=await fresh(1920,1080);const home=page.locator('.home-workspace'),bar=page.getByTestId('capture-bar');
 const modes=[['microphone','Микрофон',1],['system','Системный звук',1],['application','Приложение',1],['system_and_microphone','Система + микрофон',2],['application_and_microphone','Приложение + микрофон',2]];
 for(const[id,label,channels]of modes){
  const tile=home.getByRole('button',{name:label,exact:true});await tile.click();let dialog=page.getByRole('dialog',{name:'Параметры записи',exact:true});if(!(await dialog.isVisible()))await bar.getByRole('button',{name:'Параметры записи',exact:true}).click();await dialog.waitFor();
  const select=dialog.getByRole('combobox',{name:'Тип источника',exact:true});check(`${id}:Home/popover sync`,await select.inputValue()===id);check(`${id}:channels`,await bar.getByRole('meter').count()===channels);check(`${id}:five options`,await select.locator('option').count()===5);
  check(`${id}:mic context`,await dialog.getByRole('combobox',{name:'Микрофон',exact:true}).count()===(id.includes('microphone')?1:0));check(`${id}:app context`,await dialog.getByRole('combobox',{name:'Приложение',exact:true}).count()===(id.startsWith('application')?1:0));
  if(id.startsWith('application')){const app=dialog.getByRole('combobox',{name:'Приложение',exact:true});await app.selectOption({index:1});}
  await shot(page,'sources',id);await page.keyboard.press('Escape');
 }
 await bar.getByRole('button',{name:'Записать',exact:true}).click();await page.waitForFunction(()=>document.querySelector('[data-testid="capture-bar"]')?.dataset.state==='recording');await shot(page,'sources','application-mixed-recording');await bar.getByRole('button',{name:'Пауза',exact:true}).click();await page.waitForFunction(()=>document.querySelector('[data-testid="capture-bar"]')?.dataset.state==='paused');await shot(page,'sources','application-mixed-paused');
 check('mixed exact start IPC',await page.evaluate(()=>window.__reforged_calls.some(c=>c.cmd==='start_live'&&c.args?.source==='application_and_microphone')));await ctx.close();}
async function contacts(){for(const group of new Set(result.shots.map(s=>s.group))){const shots=result.shots.filter(s=>s.group===group);const p=await browser.newPage({viewport:{width:1600,height:1000}});await p.setContent(`<style>*{box-sizing:border-box}body{margin:0;padding:16px;background:#202020;color:#eee;font:14px Arial}article{display:grid;grid-template-columns:repeat(2,1fr);gap:10px}section{border:1px solid #444}h2{font-size:12px;padding:8px;margin:0}img{width:100%;display:block}</style><h1>VØXSTEN / Adaptive / ${group}</h1><p>Real frontend · synthetic IPC</p><article>${shots.map(s=>`<section><h2>${s.name}</h2><img src="data:image/png;base64,${readFileSync(path.join(out,s.filename)).toString('base64')}"></section>`).join('')}</article>`);await p.evaluate(()=>Promise.all([...document.images].map(i=>i.decode())));await p.screenshot({path:path.join(out,`contact-${group}.png`),fullPage:true});await p.close();}}
try{if(process.env.ADAPTIVE_SOURCES_ONLY!=='1')for(const dims of (process.env.ADAPTIVE_MOBILE_ONLY==='1'?[[390,844,1]]:[[390,844,1],[1280,720,1],[1920,1080,1],[2560,1440,1],[3840,2160,1],[1920,1080,2]])){try{await matrix(...dims)}catch(e){result.errors.push({dims,error:e.stack})}}if(process.env.ADAPTIVE_MOBILE_ONLY!=='1')try{await sources()}catch(e){result.errors.push({sources:e.stack})}
 if(process.env.ADAPTIVE_SOURCES_ONLY!=='1'&&process.env.ADAPTIVE_MOBILE_ONLY!=='1'){const{ctx,page}=await fresh(1280,720,2,'en','light');await shot(page,'english','home');check('EN five modes',await page.locator('.source-option').count()===5);await ctx.close();}
}finally{await contacts();writeFileSync(path.join(out,'manifest.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({out,shots:result.shots.length,checks:result.checks.length,failed:result.checks.filter(c=>!c.pass),errors:result.errors},null,2));await browser.close();if(result.errors.length||result.checks.some(c=>!c.pass))process.exitCode=1;}
