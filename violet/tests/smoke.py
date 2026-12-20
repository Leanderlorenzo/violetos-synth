"""Pair a loopback-only test server with the actual Rust client, using disposable app data."""
import os, subprocess, sys, time, threading, re, tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import build

build.setup()
out=build.work/'results'
out.mkdir(exist_ok=True)
ids=sys.argv[1:] or list(build.catalog)
subprocess.run([build.tc/'bin/cargo','test','--release','--offline','--no-run',*[a for p in ids for a in ['-p',p]]],cwd=build.work,check=True)
failed=[]
with tempfile.TemporaryDirectory() as prof:
    server=subprocess.Popen(['node','mac/server.cjs'],cwd=build.root,env=dict(os.environ,VIOLET_APPS_HOST='127.0.0.1',VIOLET_APPS_DATA=prof),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    pair={}
    listening=threading.Event()
    def accept(k,code):
        pair[k]=code
        if pair.get('client')==pair.get('mac'):
            server.stdin.write(code+'\n');server.stdin.flush();pair.clear()
    def monitor():
        for line in server.stdout:
            if 'Violet Apps     127.0.0.1' in line:listening.set()
            if 'phone shows' in line:accept('mac',re.search(r'\d{6}',line)[0])
            elif line.strip():print('Mac',line.strip(),flush=True)
    threading.Thread(target=monitor,daemon=True).start()
    try:
        if not listening.wait(12):raise RuntimeError('Mac companion did not start')
        for p in ids:
            pair.clear()
            test=subprocess.Popen([build.tc/'bin/cargo','test','--offline','--release','-p',p,'local_play','--','--nocapture'],cwd=build.work,env=dict(os.environ,VIOLET_LINK_TEST=str(out)),stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
            timer=threading.Timer(58,test.kill);timer.start()
            for line in test.stdout:
                if line.startswith('match '):accept('client',line.strip().split(' ')[1])
                elif any(x in line for x in ['link:', 'Link failed', 'frames ·','panicked','FAILED','test result:','assertion failed']):print(p,line.strip(),flush=True)
            if test.wait():failed.append(p)
            timer.cancel();time.sleep(.55)
    finally:
        server.stdin.close()
        server.wait(timeout=10)
if failed:raise SystemExit('Failed: '+', '.join(failed))
