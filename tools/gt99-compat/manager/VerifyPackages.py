"""Focused checks for a standalone manager. Uses a new disposable directory and no volumes or saves."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from zipfile import ZipFile

app, stock, temp = (Path(arg).resolve() for arg in sys.argv[1:])
adapter = app / 'support/gt99-compat.exe'
example = Path(__file__).parent / 'packages/SmoothText.json'
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

assert sha(stock) == '21b71d34a7c3946bec9318a795dd2dc41867dbc88dd95f6ed786e3b9b989a599'
with tempfile.TemporaryDirectory(dir=temp) as test:
    root = Path(test)
    shutil.copyfile(stock, root/'game.exe')
    def run(cmd, *args, blocked=False):
        p = subprocess.run([adapter,cmd,root,*args],stdin=subprocess.DEVNULL,
                           capture_output=True,text=True,encoding='utf8',timeout=60)
        assert (p.returncode!=0)==blocked,(args,p.stderr,p.stdout)
        return p.stderr if blocked else p.stdout

    def pack(name, descriptor, extra=None):
        with ZipFile(root/name, 'w') as z:
            z.writestr('manifest.json',json.dumps(descriptor).encode())
            if extra:
                z.writestr(extra,b'unexpected')
        return root/name

    manifest=json.loads(example.read_text(encoding='utf8'))
    sample=pack('SmoothText.gtmod',manifest)
    for bad in [dict(format='gt99-manager/package-9'),dict(actions=[{'type':'execute'}]),
                dict(recipe='wheel-shop/3'),dict(script='ignored')]:
        run('import',pack('bad.gtmod',dict(manifest,**bad)),blocked=True)
    for extra in ('mod.txt','program.exe','../outside'):
        run('import',pack('bad.gtmod',manifest,extra),blocked=True)
    assert not (root/'GT99Manager').exists() and not (root/'MODS').exists()
    run('import',sample)
    run('import',sample)
    assert len(list((root/'GT99Manager/packages').glob('*.gtmod')))==1
    run('plan','enable','gt99.manager.rims',blocked=True)
    assert not (root/'EVENTS').exists()
    cfg=root/'game.cfg'
    key='demo.smooth-text'
    def plan(*args):
        return json.loads(run('plan',*args))['token']
    def change(*args):
        run('apply',plan(*args),*args)
    old=plan('enable',key)
    assert not cfg.exists()
    cfg.write_bytes(b'hud = on')
    assert 'changed' in run('apply',old,'enable',key,blocked=True)
    assert cfg.read_bytes()==b'hud = on'
    change('enable',key)
    assert b'text = smooth' in cfg.read_bytes()
    change('settings',key,'pixel')
    assert b'text = pixel' in cfg.read_bytes()
    change('disable',key)
    assert cfg.read_bytes()==b'hud = on'
    cfg.write_bytes(b'text = smooth\n')
    run('plan','enable',key,blocked=True)
    assert sha(stock)==sha(root/'game.exe')
    print('PASS descriptor rejection, native separation, idempotent import, absent extension, stale review, settings rollback, stock integrity')

