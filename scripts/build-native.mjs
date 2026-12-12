import { spawn } from 'node:child_process';
import { copyFile, readFile, writeFile, mkdir } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
const root = fileURLToPath(new URL('../', import.meta.url));
const version = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8')).version;
const standalone = process.argv.includes('--standalone');
const staged = process.argv.includes('--stage');
if (standalone && staged) throw new Error('Choose --standalone or --stage');
if (staged) {
  const updater = await readFile(path.join(root, 'src-tauri/src/updater.rs'), 'utf8');
  const key = updater.match(/^pub const UPDATE_PUBLIC_KEY:\s*&str\s*=\s*"([^"]+)";/m)?.[1];
  const localOnly = key === 'REPLACE_WITH_MINISIGN_PUBLIC_KEY' && process.argv.includes('--allow-placeholder-key');
  if (localOnly) console.warn('Local testing only. Do not distribute this placeholder-key build.');
  else if (!/^RW[Q-T][A-Za-z0-9+/]{53}$/.test(key ?? '') || Buffer.from(key, 'base64').subarray(0, 2).toString('hex') !== '4564') {
    console.error('UPDATE_PUBLIC_KEY is missing, invalid or a placeholder. Use --allow-placeholder-key only for local tests.');
    process.exit(1);
  }
}
function run(command,args) {
  return new Promise((resolve,reject)=>{
    const child=spawn(command,args,{cwd:root,windowsHide:true,stdio:'inherit',env:{...process.env,CARGO_INCREMENTAL:'0'}});
    child.once('error',reject);child.once('exit',code=>code===0?resolve():reject(new Error(`${command} exited ${code}`)));
  });
}
await run(process.execPath,['scripts/build-ui.mjs']);
await run('cargo',['build','--release','--offline','--manifest-path','src-tauri/Cargo.toml']);
const cargoTarget=process.env.CARGO_TARGET_DIR?path.resolve(root,process.env.CARGO_TARGET_DIR):path.join(root,'src-tauri/target');
const source=path.join(cargoTarget,'release/rapoo-control.exe');
const destinationName=staged?'artifacts/release/RapooControl.exe':standalone?`RapooControl-${version}.exe`:'RapooControl.exe';
const destination=path.join(root,destinationName);
await mkdir(path.dirname(destination),{recursive:true});
await mkdir(path.join(root,'artifacts/backups'),{recursive:true});
try { await copyFile(destination,path.join(root,`artifacts/backups/RapooControl-${standalone?`${version}-`:''}${Date.now()}.exe`)); }
catch(error) { if(error.code!=='ENOENT')throw error; }
await copyFile(source,destination);
const hash=async file=>createHash('sha256').update(await readFile(path.join(root,file))).digest('hex');
const manifest={builtAt:new Date().toISOString(),version,exe:await hash(destinationName),frontend:await hash('src/app.js'),store:await hash('src/store.js'),controller:await hash('src-tauri/src/controller/mod.rs'),controllerHardware:await hash('src-tauri/src/controller/hardware.rs'),hidBackend:await hash('src-tauri/src/hid.rs'),protocolBackend:await hash('src-tauri/src/protocol.rs'),actions:await hash('src-tauri/src/actions.rs'),applications:await hash('src-tauri/src/applications.rs'),catalogScript:await hash('src-tauri/src/applications.ps1'),cursorFrontend:await hash('src/cursor-skins.js'),cursorCatalog:await hash('src/cursor-themes.json'),cursorBackend:await hash('src-tauri/src/cursor_skins.rs'),previewCacheFrontend:await hash('src/cursor-preview-cache.js'),previewCacheBackend:await hash('src-tauri/src/cursor_previews.rs'),thumbnailBackend:await hash('src-tauri/src/cursor_thumbnail.rs'),thumbnailManifest:await hash('src/cursor-preview-thumbnails.json'),aboutFrontend:await hash('src/about.js'),aboutStyles:await hash('src/about.css'),updaterBackend:await hash('src-tauri/src/updater.rs'),updateInstall:await hash('src-tauri/src/update_install.rs'),styles:await hash('src/styles.css'),tauriConfig:await hash('src-tauri/tauri.conf.json'),taskbarBackend:await hash('src-tauri/src/taskbar.rs'),taskbarMouseSvg:await hash('assets/mouse-taskbar.svg'),pollingFrontend:await hash('src/polling-view.js'),pollingBackend:await hash('src-tauri/src/polling_rate.rs'),pollingInput:await hash('src-tauri/src/polling_input.rs'),nativeMain:await hash('src-tauri/src/main.rs')};
Object.assign(manifest,{bindingsFrontend:await hash('src/application-bindings.js'),bindingsBackend:await hash('src-tauri/src/bindings.rs'),processTreeBackend:await hash('src-tauri/src/process_tree.rs'),foregroundBackend:await hash('src-tauri/src/platform.rs'),autoSwitchBackend:await hash('src-tauri/src/auto_switch.rs')});
Object.assign(manifest,{switchNoticeBackend:await hash('src-tauri/src/switch_notice.rs'),switchPopupBackend:await hash('src-tauri/src/switch_popup.rs')});
Object.assign(manifest,{lowBatteryBackend:await hash('src-tauri/src/low_battery.rs')});
Object.assign(manifest,{batteryStatusBackend:await hash('src-tauri/src/battery_status.rs')});
Object.assign(manifest,{keyCaptureFrontend:await hash('src/key-capture.js')});
Object.assign(manifest,{globalHotkeyFrontend:await hash('src/global-hotkey.js'),globalHotkeyBackend:await hash('src-tauri/src/hotkeys.rs')});
Object.assign(manifest,{installationFrontend:await hash('src/installation.js'),installationBackend:await hash('src-tauri/src/installation.rs')});
for (const name of ['commands','window','tray','background','diagnostics']) {
  manifest[name] = await hash('src-tauri/src/' + name + '.rs');
}
await writeFile(path.join(root,standalone||staged?`artifacts/native-build-${version}.json`:'artifacts/native-build.json'),JSON.stringify(manifest,null,2));
console.log(`Built ${destination}\nSHA256 ${manifest.exe}`);
