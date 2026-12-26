const {chromium:pw}=require('playwright');const assert=require('node:assert/strict');const {join}=require('node:path');const {pathToFileURL}=require('node:url');
(async()=>{const ch={executablePath:async()=>process.env.OPERLITH_CHROMIUM_PATH || pw.executablePath(),args:[]},b=await pw.launch({executablePath:await ch.executablePath(),args:ch.args,headless:true}),results=[];for(const w of [320,390,393,430])for(const zoom of [16,32]){
 const p=await b.newPage({viewport:{width:w,height:w===320?568:844},isMobile:true,hasTouch:true,deviceScaleFactor:1});
 await p.goto(pathToFileURL(join(__dirname,'Operlith-V0.5-Interactive.html')).href);if(zoom===32)await p.evaluate(()=>document.documentElement.style.fontSize='32px');
 await p.locator('#nav [data-route="Develop"]').tap();await p.locator('#mobileResources').tap();
 const resource=await p.locator('[data-tree="atlas-service"]').evaluate(e=>{const r=e.getBoundingClientRect();return {top:r.top,bottom:r.bottom,stickyBottom:document.querySelector('.mobile-context').getBoundingClientRect().bottom,hit:!!document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.closest('[data-tree="atlas-service"]')}});
 await p.locator('#mobileResources').tap();await p.locator('#mobileDetails').tap();
 const detail=await p.locator('#mobileReturn').evaluate(e=>{const r=e.getBoundingClientRect();return {top:r.top,bottom:r.bottom,stickyBottom:document.querySelector('.mobile-context').getBoundingClientRect().bottom,hit:!!document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.closest('#mobileReturn')}});
 results.push({w,zoom,resource,detail});await p.close()
} console.log(JSON.stringify(results,null,2));await b.close();
assert.equal(results.length,8,"expected all viewport and text-size combinations");
for(const {w,zoom,resource,detail} of results){
 assert.equal(resource.hit,true,`Resources control obscured: ${w}px, ${zoom}px text`);
 assert.equal(detail.hit,true,`Details control obscured: ${w}px, ${zoom}px text`);
}
})()
