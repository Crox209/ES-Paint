#!/bin/bash
set -eu
cargo build --release
app="ES-Paint.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
cp target/release/es-paint "$app/MacOS/ES-Paint.new"
mv "$app/MacOS/ES-Paint.new" "$app/MacOS/ES-Paint"
cp Info.plist "$app/"
python3 - <<'PY'
import struct,subprocess
def chunk(t,b):return t.encode()+struct.pack('>I',len(b)+8)+b
data=b''
for t,n in zip('icp4 icp5 icp6 ic07 ic08 ic09 ic10'.split(),[16,32,64,128,256,512,1024]):
 subprocess.run(['sips','-z',str(n),str(n),'Icon.png','--out','target/icon.png'],check=True,stdout=subprocess.DEVNULL)
 data+=chunk(t,open('target/icon.png','rb').read())
open('ES-Paint.app/Contents/Resources/Icon.icns','wb').write(chunk('icns',data))
PY
codesign --force --sign - ES-Paint.app
