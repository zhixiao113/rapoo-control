import { get } from 'node:https';
import { mkdir, readFile, writeFile, stat } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
const folder = path.resolve('artifacts/installer-tools');
await mkdir(folder, { recursive: true });
const helper = path.join(folder, 'verify-tools.ps1');
await writeFile(helper, `param([string]$Mode, [string]$Source, [string]$Destination)
$ErrorActionPreference = 'Stop'
if ($Mode -eq 'expand') { Expand-Archive -LiteralPath $Source -DestinationPath $Destination -Force }
elseif ($Mode -eq 'signature') { $s=Get-AuthenticodeSignature -LiteralPath $Source; @{status=[string]$s.Status;subject=$s.SignerCertificate.Subject} | ConvertTo-Json -Compress }
else { throw 'Unknown tool verification mode' }
`);
async function download(url, destination, redirects = 0) {
  if (redirects > 8 || new URL(url).protocol !== 'https:') throw Error('Invalid tool download redirect');
  const result = await new Promise((resolve, reject) => {
    const request = get(url, { headers: { 'User-Agent': 'RapooControl-Build' } }, response => {
      if ([301, 302, 303, 307, 308].includes(response.statusCode)) {
        response.resume(); resolve({ redirect: new URL(response.headers.location, url).href }); return;
      }
      if (response.statusCode !== 200) { response.resume(); reject(Error(`HTTP ${response.statusCode}`)); return; }
      let size = 0; const chunks = [];
      response.on('data', chunk => { size += chunk.length; if (size > 16 * 1024 * 1024) request.destroy(Error('Tool download too large')); else chunks.push(chunk); });
      response.on('end', () => resolve({ bytes: Buffer.concat(chunks) })); response.on('error', reject);
    });
    request.setTimeout(30000, () => request.destroy(Error('Tool download timeout'))); request.on('error', reject);
  });
  if (result.redirect) return download(result.redirect, destination, redirects + 1);
  await writeFile(destination, result.bytes);
}
const zip = path.join(folder, 'nsis-3.11.zip');
try { await stat(zip); } catch { await download('https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.11/nsis-3.11.zip', zip); }
if (createHash('sha256').update(await readFile(zip)).digest('hex') !== 'c7d27f780ddb6cffb4730138cd1591e841f4b7edb155856901cdf5f214394fa1') throw Error('NSIS SHA256 mismatch');
execFileSync('powershell.exe', ['-NoProfile', '-File', helper, '-Mode', 'expand', '-Source', zip, '-Destination', folder], { stdio: 'inherit', windowsHide: true });
const bootstrapper = path.join(folder, 'MicrosoftEdgeWebview2Setup.exe');
try { await stat(bootstrapper); } catch { await download('https://go.microsoft.com/fwlink/p/?LinkId=2124703', bootstrapper); }
const signature = JSON.parse(execFileSync('powershell.exe', ['-NoProfile', '-File', helper, '-Mode', 'signature', '-Source', bootstrapper], { encoding: 'utf8', windowsHide: true }));
if (signature.status !== 'Valid' || !signature.subject.includes('O=Microsoft Corporation')) throw Error(`Invalid WebView2 bootstrapper signature: ${signature.status}`);
await writeFile(path.join(folder, 'verification.json'), JSON.stringify({ nsisZipSha256: createHash('sha256').update(await readFile(zip)).digest('hex'), webviewSha256: createHash('sha256').update(await readFile(bootstrapper)).digest('hex'), webviewSigner: signature.subject }, null, 2));
console.log(JSON.stringify({ folder, bootstrapper, nsisSha256: 'c7d27f780ddb6cffb4730138cd1591e841f4b7edb155856901cdf5f214394fa1', webviewSigner: signature.subject }));
