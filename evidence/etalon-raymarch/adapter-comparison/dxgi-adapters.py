"""Enumerate the local DXGI adapters and the LUID format used by Chrome."""
import ctypes as c
from ctypes import wintypes as w
import json
import uuid

class Luid(c.Structure):
    _fields_=[('low',w.DWORD),('high',w.LONG)]

class AdapterDesc(c.Structure):
    _fields_=[('description',w.WCHAR*128),('vendor',w.UINT),('device',w.UINT),
              ('subsys',w.UINT),('revision',w.UINT),('vram',c.c_size_t),
              ('system_vram',c.c_size_t),('shared',c.c_size_t),('luid',Luid),
              ('flags',w.UINT)]

def method(obj, slot, result, *args):
    table=c.cast(obj,c.POINTER(c.POINTER(c.c_void_p))).contents
    return c.WINFUNCTYPE(result,c.c_void_p,*args)(table[slot])

def check(result, name):
    if result<0:
        raise OSError(f'{name} failed: 0x{result&0xffffffff:08x}')

factory=c.c_void_p()
guid=(c.c_ubyte*16).from_buffer_copy(uuid.UUID('770aae78-f26f-4dba-a829-253c83d1b387').bytes_le)
create=c.WinDLL('dxgi').CreateDXGIFactory1
create.argtypes=[c.c_void_p,c.POINTER(c.c_void_p)]
create.restype=c.c_long
check(create(guid,c.byref(factory)),'CreateDXGIFactory1')
release_factory=method(factory,2,w.ULONG)
try:
    enum=method(factory,12,c.c_long,w.UINT,c.POINTER(c.c_void_p))
    adapters=[]
    index=0
    while True:
        adapter=c.c_void_p()
        result=enum(factory,index,c.byref(adapter))
        if result & 0xffffffff == 0x887a0002:
            break
        check(result,'EnumAdapters1')
        try:
            desc=AdapterDesc()
            get=method(adapter,10,c.c_long,c.POINTER(AdapterDesc))
            check(get(adapter,c.byref(desc)),'GetDesc1')
            adapters.append({
                'name':desc.description,'vendor':f'{desc.vendor:04x}','device':f'{desc.device:04x}',
                'luid':f'{desc.luid.high},{desc.luid.low}','dedicated_bytes':desc.vram,
                'shared_bytes':desc.shared,'software':bool(desc.flags&2),
            })
        finally:
            method(adapter,2,w.ULONG)(adapter)
        index+=1
    print(json.dumps(adapters,indent=2))
finally:
    release_factory(factory)

