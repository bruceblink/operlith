const {chromium:pw}=require('playwright');const assert=require('node:assert/strict');const {join}=require('node:path');const {pathToFileURL}=require('node:url');
(async()=>{const ch={executablePath:async()=>process.env.OPERLITH_CHROMIUM_PATH || pw.executablePath(),args:[]},b=await pw.launch({executablePath:await ch.executablePath(),args:ch.args,headless:true}),p=await b.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true,deviceScaleFactor:1});await p.goto(pathToFileURL(join(__dirname,'Operlith-V0.5-Interactive.html')).href);
const out={};for(const theme of ['light','dark']){if(theme==='dark')await p.locator('#theme').tap();out[theme]=await p.evaluate(()=>{const s=getComputedStyle(document.documentElement);const l=x=>{x=x.trim();if(x.length===4)x='#'+[...x.slice(1)].map(c=>c+c).join('');const a=x.match(/[a-f0-9]{2}/gi).map(v=>parseInt(v,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return .2126*a[0]+.7152*a[1]+.0722*a[2]};const pairs=[['ink','surface'],['muted','surface'],['muted','bg'],['navtext','nav'],['green','soft'],['red','del'],['white','accent']];return Object.fromEntries(pairs.map(([a,b])=>{let x=l(a==='white'?'#fff':s.getPropertyValue('--'+a)),y=l(s.getPropertyValue('--'+b));return [a+'/'+b,(Math.max(x,y)+.05)/(Math.min(x,y)+.05)]}))})}
console.log(JSON.stringify(out,null,2));await b.close();
assert.deepEqual(Object.keys(out),["light","dark"]);
for(const [theme,pairs] of Object.entries(out)){
 assert.equal(Object.keys(pairs).length,7,`missing contrast samples: ${theme}`);
 for(const [pair,ratio] of Object.entries(pairs)){
  assert.ok(Number.isFinite(ratio)&&ratio>=4.5,`contrast below 4.5:1: ${theme} ${pair} (${ratio})`);
 }
}
})()
