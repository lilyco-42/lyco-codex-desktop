"""Exercise install.sh and real cargo-binstall with local, disposable release assets."""
from contextlib import contextmanager
import functools
import hashlib
import http.server
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import threading
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[2]
PKG = tomllib.loads((ROOT/'lyco/Cargo.toml').read_text())['package']
TARGET = f'{platform.machine()}-unknown-linux-gnu'
ASSET = f'lyco-codex-{TARGET}'
VERSION = PKG['version']


class Assets(http.server.SimpleHTTPRequestHandler):
    def copyfile(self, source, dest):
        try:
            super().copyfile(source, dest)
        except (BrokenPipeError, ConnectionResetError):
            # Binstall closes its initial existence probe before downloading again.
            pass


@contextmanager
def fixture(directory):
    handler = functools.partial(Assets, directory=directory)
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), handler) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f'http://127.0.0.1:{server.server_port}'
        finally:
            server.shutdown()
            worker.join()


class Installer(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.assets = self.root / 'release'
        self.assets.mkdir()
        self.bin = self.root / 'bin space'
        self.bin.mkdir()
        self.exe = self.bin / 'lyco-codex'
        self.payload = self.assets / ASSET
        shutil.copyfile(ROOT/'lyco/target/debug/lyco-codex', self.payload)
        self.hash()
        # Emulate only the transport. Verify the actual requested release path.
        curl = self.bin / 'curl'
        curl.write_text('''#!/usr/bin/env bash
set -eu
url=${!#}
[[ $url == "$EXPECTED/"* ]]
file=${url##*/}
while [[ $1 != -o ]]; do shift; done
[[ $2 == "$file" ]]
cp -- "$FIXTURE/$file" "$file"
''')
        curl.chmod(0o700)
        self.env = dict(HOME=str(self.root), PATH=f'{self.bin}:/usr/bin:/bin',
                        LYCO_BIN_DIR=str(self.bin), FIXTURE=str(self.assets),
                        EXPECTED=f'{PKG["repository"]}/releases/download/lyco-v{VERSION}')

    def hash(self):
        sha = hashlib.sha256(self.payload.read_bytes()).hexdigest()
        (self.assets/'SHA256SUMS').write_text(f'{sha}  {ASSET}\n')

    def install(self, *args, ok=True):
        result = subprocess.run(['bash','-s','--',*args], input=(ROOT/'install.sh').read_bytes(),
                                env=self.env, cwd=self.root, capture_output=True, timeout=15)
        self.assertEqual(result.returncode == 0, ok, result.stderr)

    def test_install_and_upgrade(self):
        self.install()
        self.assertEqual(subprocess.check_output([self.exe,'--version'], text=True).strip(),f'lyco-codex {VERSION}')
        self.install(ok=False)
        self.install('--upgrade')
        self.install('--version','../bad',ok=False)
        self.payload.write_bytes(b'broken')
        self.install('--upgrade',ok=False)
        self.hash()
        self.install('--upgrade',ok=False)
        self.assertEqual(subprocess.check_output([self.exe,'--version'], text=True).strip(),f'lyco-codex {VERSION}')

    def test_termux_route(self):
        self.env['PREFIX']=str(self.root/'files/usr')
        (Path(self.env['PREFIX'])/'tmp').mkdir(parents=True)
        self.env['EXPECTED']=f'{PKG["repository"]}/releases/download/lyco-v{VERSION}'
        name=f'lyco-codex-{platform.machine()}-linux-android'
        self.payload.rename(self.assets/name)
        (self.assets/'install-termux.sh').write_text('set -eu\nsha256sum -c SHA256SUMS\ntouch "$HOME/installed"\n')
        def entry(p): return f'{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n'
        (self.assets/'SHA256SUMS').write_text(''.join(entry(self.assets/n) for n in (name,'install-termux.sh')))
        self.install()
        self.assertTrue((self.root/'installed').exists())
        (self.assets/'install-termux.sh').write_text('exit 0')
        self.install(ok=False)

    def test_binstall(self):
        metadata=PKG['metadata']['binstall']
        self.assertEqual(metadata['pkg-fmt'],'bin')
        self.assertEqual(metadata['pkg-url'],'{ repo }/releases/download/lyco-v{ version }/{ name }-{ target }{ binary-ext }')
        dest=self.root/'binstall'
        dest.mkdir()
        env=dict(os.environ, BINSTALL_DISABLE_TELEMETRY='true',NO_PROXY='localhost,127.0.0.1',no_proxy='localhost,127.0.0.1')
        with fixture(self.assets) as url:
            subprocess.run(['cargo','binstall','--no-confirm','--no-track','--strategies','crate-meta-data',
                            '--manifest-path',str(ROOT/'Cargo.toml'),'--install-path',str(dest),
                            '--allow-insecure-http','--pkg-url',url+'/{ name }-{ target }{ binary-ext }',
                            '--target',TARGET,'lyco-codex'],env=env,cwd=self.root,check=True,timeout=40)
        self.assertEqual(subprocess.check_output([dest/'lyco-codex','--version'],text=True).strip(),f'lyco-codex {VERSION}')

if __name__ == '__main__': unittest.main(verbosity=2)
