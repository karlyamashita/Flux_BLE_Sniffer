import struct, sys
from pathlib import Path
src, dst = map(Path, sys.argv[1:])
data = src.read_bytes()
base, limit = 0x26000, 0xAC000
if len(data) < 8 or base + ((len(data)+255)//256)*256 > limit:
    raise SystemExit('Invalid firmware size')
sp, pc = struct.unpack_from('<II', data)
if not (0x20000000 < sp <= 0x20040000 and pc & 1 and base <= (pc & ~1) < base+len(data)):
    raise SystemExit(f'Invalid vector table: SP={sp:#x}, PC={pc:#x}')
n = (len(data)+255)//256
with dst.open('wb') as f:
    for i in range(n):
        payload = data[i*256:(i+1)*256].ljust(256,b'\xff')
        f.write(struct.pack('<8I',0x0A324655,0x9E5D5157,0x2000,base+i*256,256,i,n,0xADA52840)+payload+bytes(220)+struct.pack('<I',0x0AB16F30))
print(f'{dst}: {n} blocks, base {base:#x}')
