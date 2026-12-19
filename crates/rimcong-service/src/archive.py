"""Extract a single mod into a private staging directory. Invoked with python3 -I."""
from pathlib import Path
import shutil
import stat
import sys
import zipfile


def stage(source, dest):
    with zipfile.ZipFile(source) as archive:
        entries = archive.infolist()
        if len(entries) > 50000 or sum(e.file_size for e in entries) > 2 * 1024**3:
            raise ValueError('超过 50000 个文件或 2 GiB')
        candidates = []
        for item in entries:
            name = item.filename.rstrip('/')
            parts = name.split('/')
            if ('\\' in name or ':' in name or len(parts) > 64
                    or any(x in ('', '.', '..') for x in parts)
                    or stat.S_ISLNK(item.external_attr >> 16)):
                raise ValueError('压缩包包含不安全路径或符号链接')
            if [s.lower() for s in parts[-2:]] == ['about', 'about.xml']:
                candidates.append(parts[:-2])
        if len(candidates) != 1:
            raise ValueError('需要恰好一个含 About/About.xml 的模组')
        prefix = candidates[0]
        for item in entries:
            parts = item.filename.split('/')
            if item.is_dir() or parts[:len(prefix)] != prefix:
                continue
            path = dest.joinpath(*parts[len(prefix):])
            path.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(item) as src, path.open('xb') as out:
                shutil.copyfileobj(src, out)


if __name__ == '__main__':
    try:
        stage(sys.argv[1], Path(sys.argv[2]))
    except Exception as error:
        sys.exit(str(error))
