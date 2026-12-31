"""Assemble only the audited local manager modules."""
import tempfile, struct, subprocess
from pathlib import Path
root=Path(__file__).resolve().parent
def assemble(ml,name,addr,targets):
 with tempfile.TemporaryDirectory() as tmp:
  subprocess.run([ml,'/nologo','/c',str(root/'native'/(name+'.asm'))],cwd=tmp,check=True)
  obj=(Path(tmp)/(name+'.obj')).read_bytes()
 n,j=struct.unpack_from('<II',obj,36)
 if obj[20:25]!=b'.text' or obj[52:54]!=bytes(2):raise ValueError('Object layout')
 data=bytearray(obj[j:j+n])
 for tag,target in targets.items():
  needle=bytes([tag])*4
  if needle not in data:raise ValueError('Unresolved symbol')
  while needle in data:
   i=data.index(needle)
   struct.pack_into('<i',data,i,target-addr-i-4)
 return data.hex()
