const {chromium:pw}=require('playwright');const assert=require('node:assert/strict');const fs=require('node:fs');const {join}=require('node:path');const {pathToFileURL}=require('node:url');
(async()=>{
const ch={executablePath:async()=>process.env.OPERLITH_CHROMIUM_PATH || pw.executablePath(),args:[]},b=await pw.launch({executablePath:await ch.executablePath(),args:ch.args,headless:true});
const sizes=[[320,568],[375,667],[390,844],[393,852],[430,932]],routes=['Home','Develop','Data','Connect','Observe','Activity','Settings'],out=[],checks=[],errors=[],network=[];
const check=(yes,name)=>{assert.ok(yes,name);checks.push(name)};
const file=n=>pathToFileURL(join(__dirname,n)).href;
for(const [w,h] of sizes)for(const zoom of [16,32])for(const dark of [false,true]){
const p=await b.newPage({viewport:{width:w,height:h},isMobile:true,hasTouch:true,deviceScaleFactor:1});
p.on('pageerror',e=>errors.push(String(e)));p.on('request',r=>{if(/^https?:/.test(r.url()))network.push(r.url())});
await p.goto(file('Operlith-V0.5-Interactive.html'));if(zoom===32)await p.evaluate(()=>document.documentElement.style.fontSize='32px');if(dark)await p.locator('#theme').tap();
for(const r of routes){
 await p.locator('#nav [data-route="'+r+'"]').tap();await p.waitForFunction(r=>document.querySelector('#nav [aria-current=page]')?.dataset.route===r,r);
 const m=await p.evaluate(()=>{
 const rect=e=>e.getBoundingClientRect(),vis=e=>rect(e).width>0&&rect(e).height>0&&getComputedStyle(e).visibility!=="hidden";
 const nav=[...document.querySelectorAll('#nav button')].map(e=>({label:e.textContent,w:rect(e).width,h:rect(e).height,labelW:rect(e.querySelector('span')).width,scroll:e.scrollWidth,client:e.clientWidth}));
 const target=[...document.querySelectorAll('button:not(:disabled),select,input,summary')].filter(vis).map(e=>({label:(e.innerText||e.getAttribute('aria-label')||e.tagName).slice(0,40),w:rect(e).width,h:rect(e).height}));
 const pageOverflow=[...document.querySelectorAll('.main,.resource,.inspector,.metrics,.workspace-grid,.field,.card,.resource-item,.activity-item')].filter(vis).filter(e=>e.scrollWidth>e.clientWidth+2).map(e=>({cls:e.className,w:e.clientWidth,scroll:e.scrollWidth}));
 const rows=document.querySelector('.table-scroll');return{root:document.documentElement.scrollWidth,innerWidth,clientWidth:document.documentElement.clientWidth,nav,target,pageOverflow,table:rows?{client:rows.clientHeight,scroll:rows.scrollHeight,overflow:getComputedStyle(rows).overflowY}:null}
 });
 const tag=[w,h,zoom,dark?'dark':'light',r].join('-');
 check(m.root<=w&&m.innerWidth===w&&m.clientWidth===w,tag+' root viewport '+JSON.stringify(m));
 check(m.nav.length===7&&m.nav.every(n=>n.h>=44&&n.w>=44&&n.labelW<=n.w&&n.scroll<=n.client+2),tag+' nav labels & targets '+JSON.stringify(m.nav));
 const short=m.target.filter(t=>t.h<43.5||t.w<43.5);check(!short.length,tag+' visible touch targets '+JSON.stringify(short));
 check(!m.pageOverflow.length,tag+' panel overflow '+JSON.stringify(m.pageOverflow));
 if(m.table)check(m.table.scroll<=m.table.client+2&&m.table.overflow==="visible",tag+' no nested row clipping '+JSON.stringify(m.table));
 const want=(w===320&&zoom===16&&!dark&&['Develop','Data','Connect'].includes(r))||(w===393&&zoom===32&&!dark&&['Data','Settings'].includes(r))||(w===390&&zoom===16&&['Data','Connect','Settings'].includes(r));
 if(want)await p.screenshot({path:'after-'+tag+'.png',fullPage:true});
 out.push({tag,root:m.root,nav:m.nav,targetCount:m.target.length,table:m.table})
}
await p.close();
}
const p=await b.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true,deviceScaleFactor:1});await p.goto(file('Operlith-V0.5-Interactive.html'));
const nav=async r=>{await p.locator('#nav [data-route="'+r+'"]').tap();await p.waitForFunction(r=>document.querySelector('#nav [aria-current=page]')?.dataset.route===r,r)};
await nav('Develop');check(!(await p.locator('#resources').isVisible())&&!(await p.locator('#inspector').isVisible()),'portrait panels closed initially');
await p.locator('#mobileResources').tap();check(await p.locator('#resources').isVisible()&&await p.locator('#mobileResources').getAttribute('aria-expanded')==='true','resource disclosure');
await p.locator('[data-tree="tests"]').tap();check(await p.locator('[data-file]').count()===1,'selected tests resource scope');
await p.locator('#mobileResources').tap();check(!(await p.locator('#resources').isVisible()),'resource close');
await p.locator('#mobileDetails').tap();check(await p.locator('#inspector').isVisible()&&(await p.locator('#inspector').innerText()).includes('tests/service_tests.rs'),'details open current selection');
await p.locator('#mobileReturn').tap();check(!(await p.locator('#inspector').isVisible()),'details return closes panel');
await nav('Data');await p.locator('[data-row]').nth(3).tap();const id=await p.locator('[data-row]').nth(3).innerText();await p.locator('#mobileDetails').tap();check((await p.locator('#inspector').innerText()).includes(id),'selected row details available mobile');await p.screenshot({path:'after-390-details.png',fullPage:true});await p.locator('#mobileReturn').tap();
await nav('Settings');await p.locator('[data-pref="dark"][data-value="true"]').tap();check(await p.locator('html.dark').count()===1&&await p.locator('#theme').getAttribute('aria-pressed')==='true','night settings sync on mobile');await p.locator('#theme').tap();check(await p.locator('html.dark').count()===0,'night header to light sync');check(await p.locator('[data-pref="dark"][data-value="false"]').getAttribute('aria-pressed')==='true','settings selected light');
await nav('Connect');await p.locator('#inspectConnection').tap();await p.locator('#openConnection').tap();check((await p.locator('#connectionState').innerText()).includes('open · synthetic'),'touch Connect open');await p.locator('#closeConnection').tap();check((await p.locator('#connectionState').innerText()).includes('closed · synthetic'),'touch Connect close');await nav('Activity');await p.locator('#activityFilter').selectOption('Connect');check(await p.locator('[data-event]').count()===3,'touch Activity log scoped');
check(errors.length===0&&network.length===0,'no JS errors or network across portrait matrix');
await p.close();
console.log(JSON.stringify({browser:b.version(),passed:checks.length,checks,errors,network,measurements:out},null,2));await b.close()
})().catch(e=>{console.error(e);process.exit(1)});
