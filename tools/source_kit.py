"""Build one reproducible source archive from a reviewed Git index. Never publishes."""
import gzip
import hashlib
import io
from pathlib import Path
import subprocess
import sys
import tarfile

ROOT=Path(__file__).resolve().parents[1]
PROJECT='soul-engine'


def git(*args):
    return subprocess.check_output(['git',*args],cwd=ROOT)


def build(path):
    if git('diff','--name-only') or git('ls-files','--others','--exclude-standard'):
        raise SystemExit('Review unstaged and untracked paths first.')
    items = git('ls-files','--stage','-z').split(b'\0')[:-1]
    if not items:
        raise SystemExit('Empty index.')
    with path.open('xb') as raw, gzip.GzipFile(filename='',fileobj=raw,mode='wb',mtime=0) as out:
        with tarfile.open(fileobj=out,mode='w|',format=tarfile.PAX_FORMAT) as archive:
            for record in items:
                meta,name=record.decode().split('\t',1)
                mode,blob,stage=meta.split()
                f=ROOT/name
                if (mode not in ('100644','100755') or stage!='0' or f.resolve()!=f
                    or set(Path(name).parts) & {'.git','target','.private','node_modules','.env'}
                    or '\n' in name or '\\' in name or f.read_bytes()!=git('cat-file','blob',blob)):
                    raise ValueError('Review source path '+name)
                data=f.read_bytes()
                info=tarfile.TarInfo(PROJECT+'/'+name)
                info.mode=int(mode[-3:],8)
                info.size=len(data)
                archive.addfile(info,io.BytesIO(data))
    print(hashlib.sha256(path.read_bytes()).hexdigest(),path.name,len(items),'source files')


if __name__=='__main__':
    build(Path(sys.argv[1]))
