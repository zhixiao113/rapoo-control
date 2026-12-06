export function isLauncher(process) {
  const name = process.toLowerCase();
  return name.includes('launcher') || name.includes('启动器') || ['steam.exe', 'wegame.exe', 'tgp.exe', 'eadesktop.exe', 'origin.exe', 'battle.net.exe', 'battlenet.exe', 'ubisoftconnect.exe', 'upc.exe', 'hoyoplay.exe', 'bootstrapper-v2.exe'].includes(name);
}

export function normalizeProcess(value) {
  if (typeof value !== 'string') throw new Error('请选择 .exe 程序，或填写程序文件名。');
  const name = value.trim().toLowerCase();
  if (name.length > 200 || name.length <= 4 || !name.endsWith('.exe') || /[<>:"/\\|?*\p{Cc}]/u.test(value)) throw new Error('程序文件名无效。');
  return name;
}

export function normalizeApplicationPath(value) {
  if (typeof value !== 'string' || /\p{Cc}/u.test(value)) throw new Error('应用路径无效。');
  let path = value.trim().replaceAll('/', '\\');
  if (path.startsWith('\\\\?\\')) path = path.slice(4);
  path = path.replace(/\\+/g, '\\').toLowerCase();
  if (path.length > 2048 || !/^[a-z]:\\/.test(path) || /[<>"|?*\p{Cc}]/u.test(path) || path.slice(2).includes(':')) throw new Error('请选择本机完整的 EXE 路径。');
  const parts = path.slice(3).split('\\');
  if (parts.some(part => !part || part === '.' || part === '..' || /[. ]$/.test(part))) throw new Error('应用路径无效。');
  normalizeProcess(parts.at(-1));
  return path;
}

export function applicationKey(entry) {
  return `${normalizeProcess(entry.executable)}|${entry.path ? normalizeApplicationPath(entry.path) : ''}`;
}

export function applicationOwner(profiles, profileId, entry) {
  const process = normalizeProcess(entry.executable);
  const path = entry.path ? normalizeApplicationPath(entry.path) : '';
  return profiles.find(profile => profile.id !== profileId && profile.processes.includes(process)
    && (!path || !profile.applicationPaths?.[process]?.length || profile.applicationPaths[process].includes(path)));
}

export function applicationSelected(profile, entry) {
  const process = normalizeProcess(entry.executable);
  if (!profile.processes.includes(process)) return false;
  const paths = profile.applicationPaths?.[process];
  return !paths?.length || Boolean(entry.path && paths.includes(normalizeApplicationPath(entry.path)));
}

export function updateApplicationBinding(profile, entry, selected, profiles = []) {
  const process = normalizeProcess(entry.executable);
  const path = entry.path ? normalizeApplicationPath(entry.path) : '';
  if (path && path.split('\\').at(-1) !== process) throw new Error('程序文件名与路径不一致。');
  if (selected) {
    const owner = applicationOwner(profiles, profile.id, entry);
    if (owner) throw new Error(`${entry.name || process} 已由「${owner.name}」使用。`);
  }
  const next = { ...profile, processes: [...profile.processes], applicationPaths: structuredClone(profile.applicationPaths ?? {}), applicationNames: { ...profile.applicationNames } };
  const existing = next.applicationPaths[process];
  if (selected) {
    if (!next.processes.includes(process)) { next.processes.push(process); if (path) next.applicationPaths[process] = [path]; }
    else if (!path) delete next.applicationPaths[process];
    else if (existing) next.applicationPaths[process] = [...new Set([...existing, path])];
    next.applicationNames[process] = String(entry.name || process).trim().slice(0, 120);
  } else if (path && existing?.length > 1) {
    next.applicationPaths[process] = existing.filter(value => value !== path);
  } else {
    next.processes = next.processes.filter(value => value !== process);
    delete next.applicationPaths[process]; delete next.applicationNames[process];
  }
  if (next.processes.reduce((sum, name) => sum + (next.applicationPaths[name]?.length || 1), 0) > 32) throw new Error('每份配置最多关联 32 个应用程序。');
  return next;
}
