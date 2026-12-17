"""Offline process-level regression: no API keys, real filesystem/locks/processes."""
import json
import os
from pathlib import Path
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import time
import unittest
import fcntl

BIN = Path(sys.argv.pop(1) if len(sys.argv) > 1 else 'target/debug/lyco-codex').resolve()
SESSION = '0a001234-5678-4321-8100-0123456789ab'
FAKE = '''#!/usr/bin/env python3
from pathlib import Path
import json, os, sys, time
s = '0a001234-5678-4321-8100-0123456789ab'
Path('args').write_text(json.dumps(sys.argv[1:]))
Path('prompt').write_text(sys.stdin.read())
claude = sys.argv[0].endswith('claude')
print(json.dumps({'type':'system','session_id':s} if claude else {'type':'thread.started','thread_id':s}),flush=True)
if Path('block').exists():
    time.sleep(1.5)
if Path('truncate').exists(): sys.exit(0)
if claude:
    print(json.dumps({'type':'result','result':'done','is_error':False,'subtype':'success','session_id':s}))
else:
    print(json.dumps({'type':'item.completed','item':{'type':'agent_message','text':'done'}}))
    print(json.dumps({'type':'turn.completed'}))
'''


class Flows(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = Path(self.tmp.name) / '中文 repo'
        self.path.mkdir()
        self.env = dict(HOME=self.tmp.name, PATH=f'{self.path}:{os.environ["PATH"]}', TERM='xterm-256color', LANG='C.UTF-8')
        for name in ('codex', 'claude'):
            file = self.path / name
            file.write_text(FAKE)
            file.chmod(0o700)
        self.id = self.cli('new', '实现 A', '--accept', '跑测试', '--engine', 'codex')

    def cli(self, *args, ok=True):
        p = subprocess.run([BIN, *args], cwd=self.path, env=self.env, capture_output=True, text=True, timeout=12)
        self.assertEqual(p.returncode == 0, ok, (args, p.stdout, p.stderr))
        return (p.stdout if ok else p.stderr).strip()

    def state(self):
        return json.loads(self.cli('show', self.id))['progress']

    def decide(self):
        self.cli('decide', self.id, 'fork', 'https://example.org/a', 'https://example.org/b', '复用，减少维护成本')

    def test_gates(self):
        self.cli('show', '../config.toml', ok=False)
        self.cli('new', '  ', '--accept', 'ok', ok=False)
        self.cli('new', 'x', '--accept', '  ', ok=False)
        self.cli('run', self.id, ok=False)
        self.cli('verify', self.id, '--', 'true', ok=False)
        for bad in ('file:///tmp/x', 'https://x:y@example.org', 'https://example.org/a#same', 'http://insecure'):
            self.cli('decide', self.id, 'build', 'https://example.org/a', bad, 'roi', ok=False)
        self.assertFalse((self.path/'prompt').exists())
        self.decide()
        self.cli('verify', self.id, '--', 'true', ok=False)
        self.cli('research', self.id, ok=False)

    def test_both_engines(self):
        for engine in ('claude','codex'):
            self.id = self.cli('new', '写代码', '--accept', '单测', '--engine', engine)
            self.cli('research', self.id)
            self.assertIn('预研先行', (self.path/'prompt').read_text())
            self.assertIn('plan' if engine=='claude' else 'read-only', (self.path/'args').read_text())
            self.assertIsNone(self.state()['session'])
            self.decide()
            self.cli('run', self.id)
            self.assertIn('lyco_dev', (self.path/'prompt').read_text())
            self.assertEqual(self.state()['phase'], 'Review')
            self.cli('verify', self.id, '--', 'false', ok=False)
            self.assertEqual(self.state()['phase'], 'Failed')
            self.cli('verify', self.id, '--', 'test', '-s', 'prompt')
            self.assertEqual(self.state()['phase'], 'Verified')
            self.cli('note', self.id, '再检查恢复')
            self.cli('resume', self.id)
            self.assertIsNone(self.state()['proof'])
            self.assertIn('再检查恢复', (self.path/'prompt').read_text())
            self.assertIn(SESSION, (self.path/'args').read_text())
            self.assertIn('done',self.cli('logs',self.id))

    def test_public_search(self):
        tool=self.path/'gh'
        tool.write_text('''#!/usr/bin/env python3
import json,sys
assert len(sys.argv)>3 and sys.argv[1:3]==['search','repos']
print(json.dumps([dict(url='https://github.com/org/example', license=None, pushedAt='2026-01-02', stargazersCount=3)]))
''')
        tool.chmod(0o700)
        self.cli('scan',self.id,'one','two',ok=False)
        out=self.cli('scan',self.id,'one','two','three')
        self.assertEqual(out.count('https://github.com/org/example'),1)
        self.cli('research',self.id)
        self.assertIn('https://github.com/org/example',(self.path/'prompt').read_text())

    def test_interruption(self):
        self.decide()
        (self.path/'truncate').touch()
        self.cli('run',self.id,ok=False)
        self.assertEqual(self.state()['phase'],'Interrupted')
        self.assertEqual(self.state()['session'],SESSION)
        (self.path/'truncate').unlink()
        self.cli('resume', self.id)
        self.assertIn(SESSION,(self.path/'args').read_text())
        self.cli('run',self.id,'--fresh')
        self.assertNotIn(SESSION,(self.path/'args').read_text())

    def test_proxy_profile(self):
        self.cli('proxy','http://example.com:7890',ok=False)
        self.cli('proxy','0',ok=False)
        self.cli('proxy','7897')
        tool=self.path/'gh'
        tool.write_text('#!/bin/sh\nprintf "%s:%s" "$HTTPS_PROXY" "$1"')
        tool.chmod(0o700)
        self.assertEqual(self.cli('gh','--version'),'http://127.0.0.1:7897:--version')
        self.cli('proxy','off')
        self.assertEqual(self.cli('gh','$(touch hacked)'),':$(touch hacked)')
        self.assertFalse((self.path/'hacked').exists())
        self.env['CLAUDE_PROFILE']='mobile'
        self.assertEqual(self.cli('list'),'')
        self.assertEqual(self.cli('proxy'),'inherit')
        self.env['CLAUDE_PROFILE']='../bad'
        self.cli('list',ok=False)

    @unittest.skipUnless(shutil.which('tmux'),'tmux not installed')
    def test_detach_and_lock(self):
        self.decide()
        (self.path/'block').touch()
        self.cli('run',self.id,'--bg')
        end=time.monotonic()+6
        while not (self.path/'prompt').exists() and time.monotonic()<end: time.sleep(.04)
        self.assertEqual(self.state()['phase'],'Running')
        self.assertIn('E_BUSY',self.cli('run',self.id,ok=False))
        while self.state()['phase']=='Running' and time.monotonic()<end: time.sleep(.04)
        self.assertEqual(self.state()['phase'],'Review')

    def test_custom_logo(self):
        logo = Path(self.tmp.name) / 'logo.json'
        logo.write_text(json.dumps([['#ff0000', None], [None, '#0000ff']]))
        master,slave=pty.openpty()
        self.addCleanup(os.close,master)
        self.addCleanup(os.close,slave)
        fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',24,80,0,0))
        env=dict(self.env,LYCO_LOGO=str(logo))
        with subprocess.Popen([BIN,'tui'],stdin=slave,stdout=slave,stderr=slave,cwd=self.path,env=env) as p:
            output=b''
            try:
                until=time.monotonic()+5
                rendered = lambda data: re.sub(rb'\x1b\[[0-9;?]*[A-Za-z]', b'', data)
                while time.monotonic()<until and '退出'.encode() not in rendered(output):
                    if select.select([master],[],[],.3)[0]: output+=os.read(master,8192)
                output = rendered(output)
                self.assertIn('▀▄'.encode(),output)
                os.write(master,b'q')
                self.assertEqual(p.wait(timeout=2),0)
            finally:
                if p.poll() is None: p.kill()
        logo.write_text('[' * 9000)
        with subprocess.Popen([BIN,'tui'],stdin=slave,stdout=slave,stderr=slave,cwd=self.path,env=env) as p:
            try:
                self.assertNotEqual(p.wait(timeout=3),0)
            finally:
                if p.poll() is None: p.kill()

    def test_termux_width(self):
        master,slave=pty.openpty()
        self.addCleanup(os.close,master)
        self.addCleanup(os.close,slave)
        fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',24,38,0,0))
        with subprocess.Popen([BIN,'tui'],stdin=slave,stdout=slave,stderr=slave,cwd=self.path,env=self.env) as p:
            output=b''
            try:
                until=time.monotonic()+5
                # Ratatui positions each double-width glyph with a CSI cursor move.
                rendered = lambda data: re.sub(rb'\x1b\[[0-9;?]*[A-Za-z]', b'', data)
                while time.monotonic()<until and '退出'.encode() not in rendered(output):
                    if select.select([master],[],[],.3)[0]: output+=os.read(master,8192)
                output = rendered(output)
                self.assertIn(b'lyco-codex',output)
                self.assertIn('实现'.encode(),output)
                self.assertIn('退出'.encode(),output)
                self.assertIn('验收条件'.encode(),output)
                os.write(master,b'q')
                self.assertEqual(p.wait(timeout=2),0)
            finally:
                if p.poll() is None: p.kill()

if __name__=='__main__': unittest.main(verbosity=2)
