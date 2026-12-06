import test from 'node:test';
import assert from 'node:assert/strict';
import { createState, validateState, profileForForeground } from '../src/store.js';
import { normalizeApplicationPath, applicationOwner, updateApplicationBinding, applicationSelected } from '../src/application-bindings.js';

test('same executable in different installations can belong to separate profiles', () => {
  const ui = createState();
  ui.profiles[1] = updateApplicationBinding(ui.profiles[1], { executable:'game.exe', name:'Game A', path:'C:\\Games\\A\\Game.EXE' }, true, ui.profiles);
  ui.profiles[2] = updateApplicationBinding(ui.profiles[2], { executable:'game.exe', name:'Game B', path:'D:/Games/B/game.exe' }, true, ui.profiles);
  const clean = validateState(JSON.parse(JSON.stringify(ui)));
  assert.equal(profileForForeground(clean, 'GAME.EXE', '', 'c:/games/a/game.exe').id, 'creative');
  assert.equal(profileForForeground(clean, 'game.exe', '', 'D:\\Games\\B\\game.exe').id, 'focus');
  for (const path of ['', 'E:\\Other\\game.exe']) assert.equal(profileForForeground(clean, 'game.exe', '', path).id, 'daily');
  assert.equal(applicationOwner(clean.profiles, 'focus', {executable:'game.exe',path:'C:\\Games\\A\\game.exe'}).id, 'creative');
  assert.throws(() => updateApplicationBinding(clean.profiles[2], {executable:'game.exe',path:'C:\\Games\\A\\game.exe'}, true, clean.profiles), /Game|游戏配置/);
});

test('legacy name bindings retain their scope and block overlapping exact paths', () => {
  const ui = createState(); ui.profiles[1].processes = ['game.exe']; delete ui.profiles[1].applicationPaths;
  const clean = validateState(ui);
  assert.equal(profileForForeground(clean, 'game.exe').id, 'creative');
  assert.equal(profileForForeground(clean, 'game.exe', '', 'D:\\New\\game.exe').id, 'creative');
  assert.throws(() => updateApplicationBinding(clean.profiles[2], {executable:'game.exe',path:'D:\\New\\game.exe'}, true, clean.profiles), /游戏配置/);
  clean.profiles[2].processes = ['game.exe']; clean.profiles[2].applicationPaths = {'game.exe':['d:\\new\\game.exe']};
  assert.throws(() => validateState(clean), /已由/);
});

test('legacy legal Windows filenames survive validation without launching a shell', () => {
  const ui = createState(); ui.profiles[1].processes = ['Foo;Bar.EXE'];
  const clean = validateState(ui);
  assert.equal(profileForForeground(clean, 'foo;bar.exe').id, 'creative');
  assert.equal(normalizeApplicationPath('C:\\Apps\\Foo;Bar.exe'), 'c:\\apps\\foo;bar.exe');
});

test('one profile can bind multiple paths; removing one keeps others and performance', () => {
  const ui=createState(); const base=structuredClone(ui.profiles[1]);
  const a={executable:'app.exe',name:'App',path:'C:\\A\\app.exe'}, b={...a,path:'D:\\B\\app.exe'};
  let p=updateApplicationBinding(base,a,true); p=updateApplicationBinding(p,b,true);
  assert.equal(p.applicationPaths['app.exe'].length,2);
  p=updateApplicationBinding(p,a,false);
  assert.ok(!applicationSelected(p,a)); assert.ok(applicationSelected(p,b));
  assert.deepEqual(p.keys,base.keys); assert.equal(p.dpi,base.dpi);
  p=updateApplicationBinding(p,b,false); assert.deepEqual(p.processes,[]); assert.deepEqual(p.applicationPaths,{});
  assert.deepEqual(base,ui.profiles[1]);
});

test('website precedence and default ownership remain independent from path bindings', () => {
  const ui=createState(); ui.profiles[1]=updateApplicationBinding(ui.profiles[1],{executable:'chrome.exe',path:'C:\\Chrome\\chrome.exe'},true);
  ui.profiles[2].websites=['online docs']; const clean=validateState(ui);
  assert.equal(profileForForeground(clean,'chrome.exe','Online Docs','C:\\Chrome\\chrome.exe').id,'focus');
  assert.equal(profileForForeground(clean,'chrome.exe','New tab','C:\\Chrome\\chrome.exe').id,'creative');
  assert.equal(profileForForeground(clean,'launcher.exe','','C:\\Game\\launcher.exe').id,'daily');
  clean.profiles[0]=updateApplicationBinding(clean.profiles[0],{executable:'test.exe',path:'C:\\test.exe'},true);
  assert.throws(()=>validateState(clean),/默认配置/);
});

test('invalid path bindings and malformed per-application paths are rejected', () => {
  for(const path of ['game.exe','C:\\A\\..\\game.exe','\\\\server\\game.exe','C:\\game.exe:stream','C:\\bad.\\game.exe']) assert.throws(()=>normalizeApplicationPath(path));
  assert.equal(normalizeApplicationPath('\\\\?\\C:\\A (x64)\\Game.exe'),'c:\\a (x64)\\game.exe');
  for(const paths of [[],['C:\\a\\other.exe'],['C:\\a\\game.exe','c:\\a\\game.exe']]) {
    const ui=createState(); ui.profiles[1].processes=['game.exe']; ui.profiles[1].applicationPaths={'game.exe':paths};
    assert.throws(()=>validateState(ui));
  }
});
