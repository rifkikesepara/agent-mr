import fs from "node:fs";
import path from "node:path";
const pkg=JSON.parse(fs.readFileSync("package.json","utf8"))
const cfg=JSON.parse(fs.readFileSync("src-tauri/tauri.conf.json","utf8"))
const version=pkg.version
if(cfg.version!==version||!/^\d+\.\d+\.\d+$/.test(version))throw Error("Sürüm uyuşmazlığı")
const folder="src-tauri/target/release/bundle/nsis"
const name="AgentMR_"+version+"_x64-setup.exe"
const bundle=path.join(folder,name)
if(!fs.statSync(bundle).isFile())throw Error("Kurulum bulunamadı")
const signature=fs.readFileSync(bundle+".sig","utf8").trim()
if(!Buffer.from(signature,"base64").toString().startsWith("untrusted comment:"))throw Error("İmza okunamadı")
const url="https://github.com/rifkikesepara/agent-mr/releases/download/v"+version+"/"+name
const manifest={version,pub_date:new Date().toISOString(),platforms:{"windows-x86_64":{signature,url}}}
fs.writeFileSync(path.join(folder,"latest.json"),JSON.stringify(manifest,null,2)+"\n")
console.log(url)
