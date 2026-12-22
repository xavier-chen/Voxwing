"""Install only the two pinned Laya runtime assets. No Python needed at runtime."""
import hashlib
from pathlib import Path
import shutil
import sys
import tempfile
import urllib.request

REV = '0966c4fa58da6878b39e7e14cb5e93313b82d828'
BASE = 'https://huggingface.co/soyelmismo/laya-multilingual-onnx/resolve/' + REV + '/'
FILES = {
    'model-int8.onnx': 'd389d2304822a59569387e257067360a84e016aed43b407f1cfde87dadb7e485',
    'tokenizer.json': '609d8f4c067cd3950f88594c5a802616cea245823836ef5848ee4fc40aab5b6f',
}


def digest(path):
    sha = hashlib.sha256()
    with path.open('rb') as src:
        for chunk in iter(lambda: src.read(1024 * 1024), b''):
            sha.update(chunk)
    return sha.hexdigest()


def install(build, cache=None):
    folder = build / 'decision'
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        for name, sha in FILES.items():
            dest = folder / name
            if dest.is_file() and digest(dest) == sha:
                continue
            staged = Path(tmp) / name
            if cache is not None:
                shutil.copyfile(cache / name, staged)
            else:
                with urllib.request.urlopen(BASE + name, timeout=90) as src, staged.open('wb') as out:
                    shutil.copyfileobj(src, out)
            if digest(staged) != sha:
                raise ValueError('Decision asset failed checksum ' + name)
            staged.replace(dest)
            print('Installed', dest)


if __name__ == '__main__':
    install(Path('target/release'), Path(sys.argv[1]) if len(sys.argv) > 1 else None)
