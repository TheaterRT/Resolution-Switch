"""Offline policy gate. Parse the file as data, never execute it."""
from pathlib import Path
import hashlib
import os
import re
import struct
import tarfile
import tomllib


def require(ok, message):
    if not ok:
        raise ValueError(message)


def imports(data):
    def num(fmt, offset):
        return struct.unpack_from('<' + fmt, data, offset)[0]
    pe = num('I', 60)
    opt = pe + 24
    require(data[pe:pe+6] == b'PE\0\0\x64\x86' and num('H', opt) == 523, 'expected x64 PE32+')
    require(num('H', opt+70) & 0x160 == 0x160, 'DEP / ASLR')
    require(num('I', opt+216) == 0, 'delay imports')
    start = opt + num('H', pe+20)
    sections = [struct.unpack_from('<IIII', data, start+40*i+8)
                for i in range(num('H', pe+6))]

    def offset(addr):
        for _, base, size, pos in sections:
            if base <= addr < base+size:
                return addr-base+pos
        raise ValueError('invalid RVA')

    def string(pos):
        return data[pos:data.index(b'\0', pos)].decode('ascii')

    index = offset(num('I', opt+120))
    result = set()
    while num('I', index+12):
        name = string(offset(num('I', index+12))).lower()
        thunk = offset(num('I', index) or num('I', index+16))
        while symbol := num('Q', thunk):
            result.add(name + '!' + string(offset(symbol)+2))
            thunk += 8
        index += 20
    return result

import json
import sys
from zipfile import ZipFile, ZIP_DEFLATED


def digest(data):
    return hashlib.sha256(data).hexdigest()


def source():
    reviewed = json.loads(Path('scripts/reviewed.json').read_text())
    for name, expected in reviewed.items():
        data = Path(name).read_bytes()
        require(digest(data if name.endswith(('.bgra', '.res', '.ico', '.png')) else data.replace(b'\r\n', b'\n')) == expected,
                'new review required for ' + name)
    require({p.as_posix() for p in Path('src').rglob('*.rs')} == {'src/main.rs', 'src/lib.rs'},
            'unexpected module')
    for name in ['build.rs', '.cargo/config', 'tests', 'benches', 'examples']:
        require(not Path(name).exists(), 'unexpected build input ' + name)
    for path in Path('src').rglob('*.rs'):
        code = path.read_text(encoding='utf8')
        if path.name == 'main.rs':
            # One guarded registration site, a replacement must succeed before release.
            code, count = re.subn(
                r'shortcut\.valid\(\)\s*&& unsafe \{ RegisterHotKey\(hwnd, id as i32, shortcut\.0 \| MOD_NOREPEAT, shortcut\.1\) != 0 \}',
                '', code)
            require(count == 1 and 'UnregisterHotKey(hwnd, app.hot_id as i32)' in code, 'unexpected shortcut')
        restricted(code)
    main = Path('src/main.rs').read_text(encoding='utf8')
    require(main.count('ChangeDisplaySettingsExW') == 1 and
            'ChangeDisplaySettingsExW(self.name.as_ptr(), &mode, null_mut(), flags, null())' in main and
            'let flags = if test { CDS_TEST } else { 0 };' in main, 'unexpected mode API')
    require(main.count('include_bytes!') == 1 and 'include_bytes!("winter.bgra")' in main
            and Path('src/winter.bgra').stat().st_size == 816 * 100 * 4, 'unexpected artwork')
    require('Action::Global' not in main and 'app.global = register(' in main
            and main.index('fn main()') < main.index('app.global = register(') < main.index('ShowWindow('),
            'shortcut must be requested once on startup')
    require(main.index('if !register(hwnd, id, next)') < main.index('UnregisterHotKey(hwnd, self.hot_id as i32)'),
            'keep old shortcut if replacement fails')
    require('d.change(mode, true)' in main and 'd.change(old, true)' in main and
            'd.change(mode, false)' not in main, 'manual validation')
    notices = {}
    packages = tomllib.loads(Path('Cargo.lock').read_text())['package']
    require({p['name'] for p in packages} == {'resolution-switch','windows-sys','windows-link'}, 'dependencies')
    # Resolve the same Cargo home that scripts/cargo.ps1 uses for this build.
    local = Path('.tools/cargo')
    home = local if (local / 'bin/cargo.exe').is_file() else Path(
        os.environ.get('CARGO_HOME') or Path.home() / '.cargo')
    cache = home / 'registry'
    for package in packages:
        if 'source' not in package:
            continue
        name = package['name'] + '-' + package['version']
        archives = list(cache.glob('cache/*/' + name + '.crate'))
        require(len(archives) == 1, 'expected one cached archive for ' + name +
                ' in CARGO_HOME. Run cargo fetch --locked in a clean Cargo home.')
        archive = archives[0]
        require(digest(archive.read_bytes()) == package['checksum'], name)
        folder = cache / 'src' / archive.parent.name / name
        with tarfile.open(archive) as tar:
            entries = {m.name.split('/',1)[1]:m for m in tar if m.isfile()}
            actual = {p.relative_to(folder).as_posix() for p in folder.rglob('*') if p.is_file()}
            require(actual - {'.cargo-ok'} == set(entries) and 'build.rs' not in actual, name)
            for rel, m in entries.items():
                require((folder/rel).read_bytes() == tar.extractfile(m).read(), rel)
        notices[name + '-MIT.txt'] = (folder/'license-mit').read_bytes()
        print('verified', name, len(entries))
    return notices


def restricted(text):
    require(not re.search(r'ChangeDisplaySettings(?!ExW\()|CDS_(?!TEST\b)|SetDisplayConfig|DisplayConfigSet|nvapi|\bRegisterHotKey|'
                          r'OpenProcess|ProcessMemory|SetWindowsHook|SendInput|ShellExecute|'
                          r'LoadLibrary|GetProcAddress|CreateProcess|include!|std::(?:fs|net|process|thread|env)',text,re.I),
            'restricted capability')


def gate(symbols):
    require(symbols == set(Path('scripts/imports.txt').read_text().splitlines()), 'PE imports changed')


def main():
    notices = source()
    if sys.argv[1:] == ['--source']:
        return
    data = Path('target/v0.7.2/release/resolution-switch.exe').read_bytes()
    icon = Path('assets/ResolutionSwitch.ico').read_bytes()
    sizes = (16,20,24,32,40,48,64,96,128,256)
    require(struct.unpack_from('<HHH', icon) == (0,1,len(sizes)), 'icon directory')
    for i, size in enumerate(sizes):
        w, h, _, _, planes, depth, length, pos = struct.unpack_from('<BBBBHHII', icon, 6+16*i)
        frame = icon[pos:pos+length]
        require((w or 256, h or 256, planes, depth) == (size,size,1,32)
                and len(frame) == length and frame.startswith(b'\x89PNG\r\n\x1a\n')
                and struct.unpack_from('>II', frame, 16) == (size,size) and frame in data,
                'missing icon frame ' + str(size))
    print('Icon OK', len(sizes), 'sizes embedded')
    symbols = imports(data)
    gate(symbols)
    require(b"<requestedExecutionLevel level='asInvoker' uiAccess='false'/>" in data, 'manifest')
    for action, bad in [(restricted,'CDS_UPDATEREGISTRY'), (restricted,'CDS_GLOBAL'), (restricted,'RegisterHotKey('), (restricted,'std::process::Command'),
                        (restricted,'SetDisplayConfig('), (restricted,'LoadLibraryW('),
                        (gate,symbols | {'user32.dll!SendInput'}), (imports,b'MZ'+bytes(100))]:
        try:
            action(bad)
        except ValueError:
            continue
        raise ValueError('negative test failed')
    print('PE OK', len(symbols), 'imports, eight negative controls OK', digest(data))
    files = {'resolution-switch.exe': data, 'LICENSE.txt': Path('LICENSE').read_bytes(),
             'README.md': Path('docs/USAGE.md').read_bytes(), **notices}
    path = Path('dist/ResolutionSwitch-0.7.2.zip')
    if sys.argv[1:] == ['--package']:
        path.parent.mkdir(exist_ok=True)
        with ZipFile(path,'w',ZIP_DEFLATED) as z:
            for key, value in files.items():
                z.writestr(key, value)
    with ZipFile(path) as z:
        require(z.namelist() == list(files) and all(z.read(k)==v for k,v in files.items()), 'package')
    print('ZIP OK', digest(path.read_bytes()))


if __name__ == '__main__':
    main()
