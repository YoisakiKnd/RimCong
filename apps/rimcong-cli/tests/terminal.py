"""Unix smoke test for the installed terminal entry point and real XML round trip."""
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time


def smoke(binary, root, width, height, strict=False):
    env = dict(os.environ, HOME=str(root), XDG_CONFIG_HOME=str(root / 'xdg'),
               TERM='xterm-256color', NO_COLOR='1')
    for key in ('RIMCONG_INSTANCE', 'DISPLAY', 'WAYLAND_DISPLAY'):
        env.pop(key, None)
    for folder, package, name in [('Data/Core', 'ludeon.rimworld', 'Core'),
                                  ('Mods/Test', 'demo.test', '医疗扩展')]:
        about = root / folder / 'About'
        about.mkdir(parents=True)
        (about / 'About.xml').write_text(
            f'<ModMetaData><name>{name}</name><packageId>{package}</packageId></ModMetaData>',
            encoding='utf-8')
    if strict:
        (root / 'Mods/Broken').mkdir()
    xml = root / 'Config/ModsConfig.xml'
    xml.parent.mkdir()
    original = b'<ModsConfigData><activeMods><li>ludeon.rimworld</li></activeMods></ModsConfigData>'
    xml.write_bytes(original)
    cmd = [binary, '--root', str(root), '--savedatafolder', str(root)]
    master, slave = pty.openpty()
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', height, width, 0, 0))
        before = termios.tcgetattr(slave)
        args = ['tui', '--strict'] if strict else ['tui']
        with subprocess.Popen(cmd + args, stdin=slave, stdout=slave, stderr=slave,
                              env=env, cwd=root) as app:
            try:
                output = bytearray()
                deadline = time.monotonic() + 15
                while '医疗扩展'.encode() not in re.sub(rb'\x1b\[[0-9;?]*[A-Za-z]', b'', output):
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError(output[-512:])
                    if select.select([master], [], [], 0.1)[0]:
                        output.extend(os.read(master, 65536))
                os.write(master, b'r wqy' if strict else b' wq')
                while app.poll() is None:
                    if time.monotonic() > deadline:
                        raise TimeoutError('TUI did not exit')
                    if select.select([master], [], [], 0.1)[0]:
                        output.extend(os.read(master, 65536))
                assert app.returncode == 0
            finally:
                if app.poll() is None:
                    app.kill()
        assert termios.tcgetattr(slave) == before
    finally:
        os.close(master)
        os.close(slave)
    if strict:
        assert xml.read_bytes() == original
        assert not list((xml.parent / '.rimcong/backups').glob('*.bak'))
        assert '严格模式拒绝写入'.encode() in re.sub(rb'\x1b\[[0-9;?]*[A-Za-z]', b'', output)
        print('TUI strict mode after rescan, no XML changes or backups OK')
        return
    assert b'demo.test' in xml.read_bytes()
    subprocess.run(cmd + ['backup', 'restore', 'latest', '--yes'], check=True, env=env, cwd=root)
    assert xml.read_bytes() == original
    print(f'{width}x{height} CJK, save, terminal reset, restore OK')


if __name__ == '__main__':
    for size in [(80, 24), (120, 36)]:
        with tempfile.TemporaryDirectory() as directory:
            smoke(Path(sys.argv[1]).resolve(), Path(directory), *size)
    with tempfile.TemporaryDirectory() as directory:
        smoke(Path(sys.argv[1]).resolve(), Path(directory), 120, 36, strict=True)
