"""Offline release-set checks and OpenSSH detached signatures. No uploader.

The recovery key authorizes one exact candidate and release key. Verify only
with an independently authenticated root public key and latest policy digest.
"""
import argparse
import base64
from datetime import date, datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

SSH = '/usr/bin/ssh-keygen'
RECORD, SUMS, POLICY = 'RELEASE.json', 'SHA256SUMS', 'AUTHORIZATION.json'
META = {RECORD, SUMS}
SIGS = {name+'.sig' for name in META}
NAME = re.compile(r'[A-Za-z0-9_.-]+')


def NOW():
    return datetime.now(timezone.utc).date()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def regular(path):
    require(not path.is_symlink() and path.is_file(), 'expected regular file '+path.name)
    return path


def small(path, limit=2**20):
    require(regular(path).stat().st_size <= limit, 'oversized '+path.name)
    return path.read_bytes()


def canonical(value):
    return (json.dumps(value,sort_keys=True,separators=(',',':'),allow_nan=False)+'\n').encode()


def parse(data):
    def unique(items):
        result = dict(items)
        require(len(items)==len(result), 'duplicate JSON field')
        return result
    value = json.loads(data.decode('utf8'),object_pairs_hook=unique)
    require(type(value) is dict, 'expected JSON object')
    canonical(value)  # reject nonfinite numbers
    return value


def outside(dest, *inputs):
    require(not dest.exists() and not dest.is_symlink(), 'output must be new')
    for old in inputs:
        if old:
            require(old.resolve() not in dest.resolve().parents, 'output inside input refused')


def put(path, data):
    with path.open('xb') as out:
        out.write(data)


def iso(value):
    day = date.fromisoformat(value)
    require(value == day.isoformat(), 'expected YYYY-MM-DD')
    return day


def positive(n):
    return type(n) is int and n>0


def name(s):
    require(isinstance(s,str) and NAME.fullmatch(s) and s not in ('.','..'), 'bad name')
    return s


def hashfile(path):
    h = sha256()
    with regular(path).open('rb') as f:
        for chunk in iter(lambda:f.read(1024*1024), b''):
            h.update(chunk)
    return h.hexdigest()


def directory(folder):
    require(folder.is_dir() and not folder.is_symlink(), 'expected a release directory')
    files = {name(regular(p).name) for p in folder.iterdir()}
    require(len(files)==len({v.lower() for v in files}), 'duplicate names ignoring case')
    return files


def check(folder, signed=False, prepared=False):
    actual = directory(folder)
    data, sums = small(folder/RECORD), small(folder/SUMS, 8*2**20)
    r = parse(data)
    name(r['product'])
    name(r['version'])
    require(positive(r['sequence']), 'invalid release sequence')
    require(isinstance(r['tree'],str) and re.fullmatch(r'[0-9a-f]{40}',r['tree']), 'missing revision')
    require(iso(r['created']) <= NOW() < iso(r['expires']), 'expired or future release')
    if signed:
        require(r['status']=='signed-candidate' and r['release_key'], 'expected signed record')
        require(data==canonical(r), 'noncanonical signed record')
    else:
        require(r['status']=='private-unsigned' and r['release_key'] is None, 'expected unsigned record')
        require('reviewed_sha256' not in r, 'reserved metadata field')
    require(sha256(sums).hexdigest()==r['checksums_sha256'], 'checksums digest mismatch')
    lines = sums.decode('ascii').split('\n')
    if lines[-1]=='':
        lines.pop()
    files = set()
    for line in lines:
        m = re.fullmatch(r'([0-9a-f]{64})  ([A-Za-z0-9_.-]+)',line)
        require(m, 'bad checksums line')
        digest, file = m.groups()
        name(file)
        require(file not in files and file not in META|SIGS, 'duplicate or reserved entry')
        require(hashfile(folder/file)==digest,'payload hash mismatch for '+file)
        files.add(file)
    require(files and actual==files|META|(SIGS if signed and not prepared else set()),'payload inventory mismatch')
    return r,data,sums,sorted(files)


def ssh(*args, data=b''):
    # No agent sockets, SSH configuration, environment-provided askpass or uploader.
    # Encrypted private keys use the signing operator's terminal prompt.
    run = subprocess.run([SSH,*map(str,args)],input=data,stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE,env={'PATH':'/usr/bin:/bin','LC_ALL':'C'})
    require(run.returncode==0, 'OpenSSH rejected '+str(args[0])+' '+str(args[1]))
    return run.stdout


def public(data):
    parts = [p.decode('ascii') for p in data.strip().split()[:2]]
    require(len(parts)==2 and parts[0]=='ssh-ed25519' and
            re.fullmatch(r'[A-Za-z0-9+/=]+', parts[1]), 'expected one Ed25519 public key')
    require(len(data.strip().splitlines())==1,'public key list refused')
    raw = base64.b64decode(parts[1],validate=True)
    require(base64.b64encode(raw).decode()==parts[1], 'noncanonical key')
    return ' '.join(parts[:2])


def fingerprint(pub):
    # Let the same maintained tool validate the key format and print its identity.
    fields = ssh('-l','-E','sha256','-f','-',data=(pub+'\n').encode()).decode().split()
    require(fields[0]=='256' and fields[1].startswith('SHA256:'), 'unexpected key type')
    return fields[1]


def namespace(kind, lab):
    return 'soul-'+('practice-' if lab else '')+kind+'-v1'


def signature(secret, kind, data, lab):
    return ssh('-Y','sign','-f',regular(secret).resolve(),'-n',namespace(kind,lab),data=data)


def verify_sig(pub, kind, data, sig, lab):
    with TemporaryDirectory(prefix='soul-verify-') as scratch:
        allowed = Path(scratch)/'allowed'
        detached = Path(scratch)/'detached'
        put(allowed,('soul '+pub+'\n').encode())
        put(detached,sig)
        ssh('-Y','verify','-f',allowed,'-I','soul','-n',namespace(kind,lab),'-s',detached,data=data)


def bound(r, data, key_id):
    result = dict(r,status='signed-candidate',release_key=key_id,reviewed_sha256=sha256(data).hexdigest())
    return canonical(result)


def write_policy(dest, root_key, root, p, lab):
    data = canonical(p)
    sig = signature(root_key,'authorization',data,lab)
    verify_sig(root,'authorization',data,sig,lab)
    dest.mkdir(mode=0o700)
    put(dest/POLICY,data)
    put(dest/(POLICY+'.sig'),sig)
    return sha256(data).hexdigest()


def read_policy(folder, trusted_root, pin, lab=False):
    require(directory(folder)=={POLICY,POLICY+'.sig'}, 'unexpected policy inventory')
    data = small(folder/POLICY)
    require(sha256(data).hexdigest()==pin, 'policy does not match independently pinned digest')
    root = public(small(trusted_root,8192))
    verify_sig(root,'authorization',data,small(folder/(POLICY+'.sig'),8192),lab)
    p = parse(data)
    require(data==canonical(p) and p['schema']=='soul-release-authorization/1', 'unexpected policy format')
    require(p['purpose']==('practice' if lab else 'release'), 'policy purpose mismatch')
    require(p['decision'] in ('authorize','revoke') and positive(p['epoch']), 'invalid policy')
    require(iso(p['issued'])<=NOW(), 'future policy')
    require(p['recovery_id']==fingerprint(root), 'untrusted recovery key')
    require(p['public_key']==public(p['public_key'].encode()) and p['public_key']!=root,'key separation')
    require(p['key_id']==fingerprint(p['public_key']), 'signer fingerprint mismatch')
    return p


def authorize(candidate, dest, root_pub, root_key, signer_pub, expires, expected_digest,
              previous=None, pin=None, lab=False):
    outside(dest,candidate,previous)
    r,raw,_,_ = check(candidate)
    require(sha256(raw).hexdigest()==expected_digest, 'review digest changed')
    root = public(small(root_pub,8192))
    signer = public(small(signer_pub,8192))
    require(root!=signer, 'recovery and release keys must differ')
    require(NOW()<iso(expires)<=iso(r['expires']), 'invalid authorization expiry')
    require(bool(previous)==bool(pin), 'previous policy and pin must be paired')
    epoch, retired = 1,[]
    if previous:
        old = read_policy(previous,root_pub,pin,lab)
        require(old['product']==r['product'], 'wrong product trust chain')
        require(r['sequence']>old['sequence'], 'new authorization requires a higher release sequence')
        require(r['version']!=old['version'], 'reusing prior version refused')
        epoch,retired = old['epoch']+1,old['retired_keys']
        if old['public_key']!=signer:
            retired = sorted(set(retired+[old['key_id']]))
    else:
        require(r['sequence']==1,'first authorization requires sequence 1')
    key_id = fingerprint(signer)
    require(key_id not in retired,'retired signer')
    p = dict(schema='soul-release-authorization/1',purpose='practice' if lab else 'release',
             decision='authorize',epoch=epoch,previous=pin,retired_keys=retired,
             issued=NOW().isoformat(),expires=expires,recovery_id=fingerprint(root),
             public_key=signer,key_id=key_id,product=r['product'],version=r['version'],
             sequence=r['sequence'],reviewed_sha256=expected_digest,
             signed_sha256=sha256(bound(r,raw,key_id)).hexdigest())
    return write_policy(dest,root_key,root,p,lab)


def revoke(previous,pin,dest,root_pub,root_key,lab=False):
    outside(dest,previous)
    old = read_policy(previous,root_pub,pin,lab)
    require(old['decision']=='authorize','already revoked')
    p = dict(old,decision='revoke',epoch=old['epoch']+1,issued=NOW().isoformat(),
             previous=pin,retired_keys=sorted(set(old['retired_keys']+[old['key_id']])))
    return write_policy(dest,root_key,public(small(root_pub,8192)),p,lab)


def active(folder, root_pub, pin, expected, lab):
    p = read_policy(folder,root_pub,pin,lab)
    require(p['decision']=='authorize' and p['key_id'] not in p['retired_keys'],'release key revoked')
    require(NOW()<iso(p['expires']),'authorization expired')
    require(all(p[key]==expected[key] for key in ('product','version','sequence','epoch')),
            'unexpected product, version, sequence or authorization epoch')
    return p


def verify(folder, policy, root_pub, pin, expected, lab=False):
    p = active(policy,root_pub,pin,expected,lab)
    r,raw,sums,files = check(folder,True)
    require(sha256(raw).hexdigest()==p['signed_sha256'] and
            r['reviewed_sha256']==p['reviewed_sha256'] and
            r['release_key']==p['key_id'],'release outside signed authorization')
    require(all(r[k]==p[k] for k in ('product','version','sequence')), 'release scope mismatch')
    for filename,kind,data in [(RECORD,'manifest',raw),(SUMS,'checksums',sums)]:
        verify_sig(p['public_key'],kind,data,small(folder/(filename+'.sig'),8192),lab)
    return len(files)


def sign(candidate, dest, policy, root_pub, pin, expected, signer_key, lab=False):
    p = active(policy,root_pub,pin,expected,lab)
    r,raw,sums,files = check(candidate)
    require(sha256(raw).hexdigest()==p['reviewed_sha256'], 'unreviewed manifest')
    signed = bound(r,raw,p['key_id'])
    require(sha256(signed).hexdigest()==p['signed_sha256'], 'unexpected transformed manifest')
    outside(dest,candidate,policy)
    with TemporaryDirectory(dir=dest.parent,prefix='.soul-sign-') as work:
        tmp = Path(work)/'release'
        tmp.mkdir(mode=0o700)
        for f in files:
            shutil.copyfile(regular(candidate/f),tmp/f)
        put(tmp/RECORD,signed)
        put(tmp/SUMS,sums)
        check(tmp, signed=True, prepared=True)
        for f,kind,data in [(RECORD,'manifest',signed),(SUMS,'checksums',sums)]:
            sig = signature(signer_key,kind,data,lab)
            verify_sig(p['public_key'],kind,data,sig,lab)
            put(tmp/(f+'.sig'),sig)
        count = verify(tmp,policy,root_pub,pin,expected,lab)
        require(not dest.exists() and not dest.is_symlink(), 'destination appeared')
        tmp.rename(dest)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='action',required=True)
    for command in ('check','authorize','inspect','revoke','sign','verify'):
        p = commands.add_parser(command)
        if command in ('check','authorize','sign','verify'):
            p.add_argument('release',type=Path)
        if command in ('authorize','revoke','sign'):
            p.add_argument('output',type=Path,help='new destination directory')
        if command!='check':
            p.add_argument('--root',type=Path,required=True,help='independently authenticated recovery PUBLIC key')
        if command in ('authorize','revoke'):
            p.add_argument('--root-key',type=Path,required=True,help='offline recovery private key')
        if command=='authorize':
            p.add_argument('--signer',type=Path,required=True,help='release PUBLIC key')
            p.add_argument('--expires',required=True)
            p.add_argument('--reviewed',required=True,help='reviewed unsigned RELEASE.json SHA-256')
            p.add_argument('--previous',type=Path)
            p.add_argument('--previous-pin')
        if command in ('inspect','revoke','sign','verify'):
            p.add_argument('--policy',type=Path,required=True,help='trusted policy directory')
            p.add_argument('--pin',required=True,help='independent latest AUTHORIZATION.json SHA-256')
        if command in ('sign','verify'):
            p.add_argument('--product',required=True)
            p.add_argument('--version',required=True)
            p.add_argument('--sequence',type=int,required=True)
            p.add_argument('--epoch',type=int,required=True)
        if command=='sign':
            p.add_argument('--key',type=Path,required=True,help='release private key')
    a = parser.parse_args()
    if a.action=='check':
        r,raw,sums,files = check(a.release)
        print('INTEGRITY ONLY, UNSIGNED',r['product'],r['version'],'sequence',r['sequence'],'files',len(files))
        print('reviewed manifest SHA-256',sha256(raw).hexdigest())
        print('tree',r['tree'],'expires',r['expires'])
    elif a.action=='authorize':
        digest = authorize(a.release,a.output,a.root,a.root_key,a.signer,a.expires,
                           a.reviewed,a.previous,a.previous_pin)
        print('Signed authorization SHA-256',digest)
    elif a.action=='revoke':
        digest = revoke(a.policy,a.pin,a.output,a.root,a.root_key)
        print('STOP. Signed revocation SHA-256',digest)
    elif a.action=='inspect':
        p = read_policy(a.policy,a.root,a.pin)
        print(json.dumps(p,indent=2))
        print('Authenticated policy only. Expiry and scope checks occur during verify.')
    else:
        args = (a.policy,a.root,a.pin,vars(a))
        if a.action=='sign':
            n = sign(a.release,a.output,*args,a.key)
            print('Signed and locally verified',n,'payloads. Publication remains a separate decision.')
        else:
            n = verify(a.release,*args)
            print('VERIFIED',a.product,a.version,'sequence',a.sequence,'epoch',a.epoch,'payloads',n)


if __name__=='__main__':
    try:
        main()
    except (ValueError,TypeError,KeyError,OSError,RecursionError) as exc:
        sys.exit('STOP · '+str(exc))
