const {chromium:pw}=require('playwright');const assert=require('node:assert/strict');const {join}=require('node:path');const {pathToFileURL}=require('node:url');
(async()=>{
const ch={executablePath:async()=>process.env.OPERLITH_CHROMIUM_PATH || pw.executablePath(),args:[]};const browser=await pw.launch({executablePath:await ch.executablePath(),args:ch.args,headless:true});
const p=await browser.newPage({viewport:{width:1440,height:1000}}),checks=[],errors=[],network=[];
p.on('pageerror',e=>errors.push(String(e)));p.on('request',r=>{if(/^https?:/.test(r.url()))network.push(r.url())});
await p.goto(pathToFileURL(join(__dirname,'Operlith-V0.5-Interactive.html')).href);
const check=(ok,name)=>{assert.ok(ok,name);checks.push(name)};
const nav=async r=>{await p.locator('#nav [data-route="'+r+'"]').click();await p.waitForFunction(r=>document.querySelector('#nav [aria-current=page]')?.dataset.route===r,r)};
const routes=['Home','Develop','Data','Connect','Observe','Activity','Settings'];
await verifyHomeGeometry(p,check);
for(let size of [16,32])for(let width of [1440,1280,768,390]){
await p.setViewportSize({width,height:1000});await p.evaluate(s=>document.documentElement.style.fontSize=s+'px',size);
for(let r of routes){await nav(r);const w=await p.evaluate(()=>[document.documentElement.scrollWidth,innerWidth]);check(w[0]<=w[1],size+':'+width+':'+r+' root width '+w)}
}
await p.evaluate(()=>document.documentElement.style.removeProperty('font-size'));await p.setViewportSize({width:1440,height:1000});await nav('Home');
check(await p.locator('.resource-item').count()===4,'4 synthetic resources');
await p.locator('#resourceSearch').fill('nothing');check(await p.locator('.resource-item').count()===0,'resource search empty');
await p.locator('#resourceSearch').fill('atlas');check(await p.locator('.resource-item').count()===3,'resource search match');
await p.locator('#resourceSearch').fill('');if(await p.locator('[data-resource="repo"]').count())await p.locator('[data-resource="repo"]').click(); // current may already be selected
await p.screenshot({path:'01-home.png',fullPage:true});
await p.locator('#openSelected').click();check((await p.locator('#main h1').innerText())==='Changes','resource open -> Develop');
await p.locator('[data-tree="tests"]').click();check(await p.locator('[data-file]').count()===1,'file folder scope filtered');check((await p.locator('#inspector').innerText()).includes('tests/service_tests.rs'),'file scope selected stable');
await p.locator('[data-tree="migrations"]').click();check(await p.locator('[data-file]').count()===0,'empty file scope');check(await p.locator('#review').isDisabled(),'no review without selected file');
await p.locator('[data-tree="atlas-service"]').click();await p.locator('[data-file="0"]').click();await p.locator('#wrap').click();check(await p.locator('.diff.wrap').count()===1,'diff wrap preserved');await p.locator('#review').click();
await p.screenshot({path:'02-develop.png',fullPage:true});
await nav('Home');await p.locator('[data-resource="db"]').click();check((await p.locator('#main .primary-resource').innerText()).includes('PostgreSQL'),'Home selection updates');await p.locator('#openSelected').click();
check((await p.locator('#main h1').innerText())==='Database','resource open -> Data');
await p.locator('#pageSize').selectOption('20');check(await p.locator('tbody tr').count()===20,'page size 20');await p.locator('#next').click();check((await p.locator('.pager').innerText()).includes('21–40 of 100'),'pagination correct');await p.locator('[data-row]').nth(1).click();check((await p.locator('#inspector').innerText()).includes(await p.locator('[data-row]').nth(1).innerText()),'selected row details');
await p.locator('#editorToggle').click();check(!(await p.locator('#sql').isVisible()),'SQL collapse');await p.locator('#editorToggle').click();
await p.locator('#sql').fill('DELETE FROM orders');await p.locator('#run').click();check((await p.locator('.results-card').innerText()).includes('rejected'),'non-SELECT rejected');
await p.locator('#sql').fill('SELECT id FROM orders');await p.locator('#run').click();await p.locator('#cancel').click();await p.waitForTimeout(850);check((await p.locator('.results-card').innerText()).includes('cancelled'),'query cancel no late overwrite');
await p.locator('#run').click();await p.waitForSelector('#next');check(await p.locator('tbody tr').count()===20,'SQL fixed synthetic output remains page-size 20');
await p.screenshot({path:'03-data.png',fullPage:true});
await nav('Observe');await p.locator('#pause').click();check((await p.locator('#pause').innerText()).includes('Resume'),'Observe pause consistent');await p.locator('#procFilter').fill('build');check(await p.locator('#procRows tr').count()===1,'process filter');await p.locator('[data-proc]').click();check((await p.locator('#inspector').innerText()).includes('build-worker'),'process detail');await p.locator('#procFilter').fill('');await p.locator('#procSort').selectOption('memory');check((await p.locator('#procRows tr').first().innerText()).includes('database-demo'),'memory sort');await p.screenshot({path:'04-observe.png',fullPage:true});
await nav('Home');await p.locator('[data-resource="ssh"]').click();await p.locator('#openSelected').click();
check(await p.locator('#openConnection').isDisabled(),'must inspect before synthetic open');await p.locator('#connectionAlias').fill('Local fixture test');await p.locator('#inspectConnection').click();check(!(await p.locator('#openConnection').isDisabled()),'inspection enables synthetic open');await p.locator('#openConnection').click();check((await p.locator('#connectionState').innerText()).includes('open · synthetic'),'mock open');
await p.screenshot({path:'05-connect-open.png',fullPage:true});
await nav('Activity');await p.locator('#activityFilter').selectOption('Connect');check(await p.locator('[data-event]').count()===2,'connection scoped activity');await p.locator('[data-event]').first().click();check((await p.locator('#inspector').innerText()).includes('Actual action'),'activity detail marks no actual action');
await nav('Connect');check(await p.locator('#closeConnection').isVisible(),'session retained across navigation');await p.locator('#closeConnection').click();check((await p.locator('#connectionState').innerText()).includes('closed · synthetic'),'mock close');await p.locator('#connectionAlias').fill('Edited fixture');check(await p.locator('#openConnection').isDisabled(),'profile edit invalidates inspection');
await nav('Activity');check(await p.locator('[data-event]').count()===3,'close logged in scoped activity');await p.screenshot({path:'06-activity.png',fullPage:true});
await nav('Settings');check(await p.locator('.settings-nav button').count()===4,'settings groups');await p.screenshot({path:'07-settings-appearance.png',fullPage:true});
await p.locator('[data-pref="dark"][data-value="true"]').click();check(await p.locator('html.dark').count()===1&&await p.locator('#theme').getAttribute('aria-pressed')==='true','settings dark reflects header');
await p.locator('[data-pref="compact"][data-value="true"]').click();check(await p.locator('html.compact').count()===1&&await p.locator('#density').getAttribute('aria-pressed')==='true','settings compact reflects header');
await p.locator('[data-pref="focus"][data-value="true"]').click();check(await p.locator('html.focus-mode').count()===1,'settings focus');
await nav('Data');check(!(await p.locator('#resources').isVisible())&&!(await p.locator('#inspector').isVisible()),'focus affects work area');await p.locator('#focusMode').click();check(await p.locator('#resources').isVisible(),'focus restore');
await nav('Settings');await p.locator('[data-setting="Workspace"]').click();await p.screenshot({path:'11-settings-workspace.png',fullPage:true});await p.locator('#settingLanding').selectOption('Connect');await p.locator('#simulateStartup').click();check((await p.locator('#main h1').innerText())==='Connections','startup preference mock applied');
await nav('Settings');await p.locator('[data-setting="Permissions"]').click();check((await p.locator('#main').innerText()).includes('OFF · cannot enable'),'AI default off');check(await p.locator('#main').getByRole('button',{name:/enable/i}).count()===0,'no AI enable control');await p.screenshot({path:'08-settings-permissions-dark.png',fullPage:true});
await p.locator('[data-setting="Workspace"]').click();await p.locator('[data-pref="showPlanned"][data-value="false"]').click();await nav('Connect');check(await p.locator('.details-card').count()===0,'planned visibility preference');await nav('Settings');await p.locator('[data-setting="Workspace"]').click();await p.locator('[data-pref="showPlanned"][data-value="true"]').click();await nav('Connect');check(await p.locator('.details-card').count()===1,'planned modules restored');await p.locator('.details-card summary').click();check((await p.locator('.details-card').innerText()).includes('No HTTP requests'),'planned no misleading availability');
await nav('Settings');await p.locator('[data-setting="Local data"]').click();await p.screenshot({path:'12-settings-local-data.png',fullPage:true});await p.locator('#requestClear').click();await p.locator('#cancelClear').click();check(await p.locator('#requestClear').isVisible(),'history clear cancellation');await p.locator('#requestClear').click();await p.locator('#confirmClear').click();await nav('Activity');check(await p.locator('[data-event]').count()===0,'clear preview event list only');
await nav('Data');await p.locator('#run').click();await nav('Observe');await p.waitForTimeout(850);await nav('Activity');await p.locator('#activityFilter').selectOption('Data');check((await p.locator('#main').innerText()).includes('Preview finished · 100 synthetic rows'),'async query result scoped to originating Data route');await nav('Home');await nav('Develop');await p.goBack();check((await p.locator('#main h1').innerText())==='Workspace','Browser back route');await p.goForward();check((await p.locator('#main h1').innerText())==='Changes','Browser forward route');
await p.locator('#theme').click();await p.locator('#density').click();await p.setViewportSize({width:390,height:844});await nav('Settings');await p.locator('[data-setting="Appearance"]').click();await p.screenshot({path:'09-mobile-settings.png',fullPage:true});await nav('Connect');await p.screenshot({path:'10-mobile-connect.png',fullPage:true});
await p.goto(pathToFileURL(join(__dirname,'Operlith-V0.5-Interactive.html')).href);await verifyHome(p);await verifyNavigation(p);await verifyProcessAndHistory(p);check(true,'polished search, keyboard, process selection and history');
check(errors.length===0,'no JS errors');check(network.length===0,'no network');
console.log(JSON.stringify({browser:browser.version(),passed:checks.length,checks,errors,network},null,2));await browser.close()
})().catch(e=>{console.error(e);process.exit(1)});

async function verifyHomeGeometry(page, check) {
  for (const [width, height] of [[1280, 720], [1440, 620]]) {
    await page.setViewportSize({ width, height });
    await page.locator('#openSelected').scrollIntoViewIfNeeded();
    const geometry = await page.evaluate(() => {
      const browser = document.querySelector('.home-browser').getBoundingClientRect();
      const preview = document.querySelector('.primary-resource').getBoundingClientRect();
      const button = document.querySelector('#openSelected');
      const target = button.getBoundingClientRect();
      const inside = rect => rect.top >= browser.top - 1 && rect.bottom <= browser.bottom + 1 &&
        rect.left >= browser.left - 1 && rect.right <= browser.right + 1;
      const hit = document.elementFromPoint(target.left + target.width / 2, target.top + target.height / 2);
      return inside(preview) && inside(target) && button.contains(hit);
    });
    check(geometry, 'Home resource action is contained and reachable at ' + width + '×' + height);
  }
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.locator('#main').evaluate(main => { main.scrollTop = 0; });
}

async function verifyHome(page) {
  const search = page.locator('#resourceSearch');
  const open = page.locator('#openSelected');
  assert.match(await page.locator('.primary-resource').innerText(), /atlas-service/);
  await search.fill('PostgreSQL');
  assert.equal(await page.locator('#homeResourceList [data-resource]').count(), 1);
  assert.match(await page.locator('.primary-resource').innerText(), /PostgreSQL/);
  assert.match(await page.locator('#inspector').innerText(), /PostgreSQL/);
  assert.equal(await page.locator('[data-resource="db"]').getAttribute('aria-pressed'), 'true');
  assert.match(await open.innerText(), /Data/);

  await search.fill('no matching resource');
  assert.equal(await page.locator('#homeResourceList [data-resource]').count(), 0);
  assert.equal(await open.isDisabled(), true);
  await page.locator('#clearResourceSearch').click();
  assert.equal(await search.inputValue(), '');
  assert.equal(await page.locator('[data-resource="repo"]').getAttribute('aria-pressed'), 'true');
  assert.match(await page.locator('.primary-resource').innerText(), /atlas-service/);

  await page.locator('[data-resource="ssh"]').press('Enter');
  assert.equal(await page.locator('[data-resource="ssh"]').getAttribute('aria-pressed'), 'true');
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.resource), 'ssh');
  await search.fill('PostgreSQL');
  await search.press('Enter');
  assert.equal(await page.locator('#main h1').innerText(), 'Database');
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#main h1')), true);
}

async function verifyNavigation(page) {
  await page.locator('#nav [data-route="Home"]').click();
  await page.locator('#skipToContent').press('Enter');
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#main h1')), true);
  assert.equal(await page.locator('#resourceSearch').inputValue(), '');
  await page.locator('[data-resource="repo"]').click();
  await page.locator('#resourceSearch').fill('PostgreSQL');
  await page.locator('#openSelected').click();
  assert.equal(await page.locator('#main h1').innerText(), 'Database');
  await page.locator('#nav [data-route="Home"]').click();
  assert.equal(await page.locator('#resourceSearch').inputValue(), '');
  await page.locator('[data-resource="host"]').click();
  await page.locator('#openSelected').click();
  assert.equal(await page.locator('#main h1').innerText(), 'System diagnostics');
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#main h1')), true);
}

async function verifyProcessAndHistory(page) {
  await page.locator('#nav [data-route="Observe"]').click();
  const search = page.locator('#procFilter');
  await search.fill('build');
  assert.match(await page.locator('#inspector h2').first().innerText(), /build-worker/);
  await search.fill('no matching process');
  assert.equal(await page.locator('[data-proc]').count(), 0);
  assert.equal(await page.locator('#inspector h2').first().innerText(), 'No process selected');
  await search.fill('database');
  assert.match(await page.locator('#inspector h2').first().innerText(), /database-demo/);
  await page.locator('#nav [data-route="Home"]').click();
  await page.locator('#nav [data-route="Data"]').click();
  await page.goBack();
  assert.match(await page.locator('#status').innerText(), /Home workspace/);
  await page.goForward();
  assert.match(await page.locator('#status').innerText(), /Data workspace/);
}
