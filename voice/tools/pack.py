# Makes Serena's model small: a skeleton (skeleton.onnx) and its numbers (weights.bin), from the
# 4-bit model of Kitten TTS 2 Nano. Byte-voice turns the numbers back into plain ones when it starts.
#   python -P pack.py kitten_tts_2_nano_en_int4.onnx outdir
import sys,struct,zlib
import numpy as np
def vi(b,i):
    r=s=0
    while True:
        c=b[i]; i+=1; r|=(c&127)<<s; s+=7
        if c<128: return r,i
def ev(n):
    o=bytearray()
    while True:
        c=n&127; n>>=7
        o.append(c|(128 if n else 0))
        if not n: return bytes(o)
def fields(b):
    i=0
    while i<len(b):
        k,i=vi(b,i); f,w=k>>3,k&7
        if w==0: v,i=vi(b,i)
        elif w==2: n,i=vi(b,i); v=b[i:i+n]; i+=n
        elif w==5: v=b[i:i+4]; i+=4
        else: v=b[i:i+8]; i+=8
        yield f,w,v
def put(fs):
    o=bytearray()
    for f,w,v in fs: o+=ev(f<<3|w)+(ev(v) if w==0 else (ev(len(v))+v if w==2 else v))
    return bytes(o)
def ints(fs,k):
    l=[]
    for f,w,v in fs:
        if f==k:
            if w==0: l.append(v)
            else:
                i=0
                while i<len(v): d,i=vi(v,i); l.append(d)
    return l
class T:  # a constant tensor
    def __init__(s,b):
        fs=list(fields(b)); s.b=b; s.type=next(v for f,w,v in fs if f==2); s.dims=ints(fs,1); s.name=next((v for f,w,v in fs if f==8),b'')
        raw=next((v for f,w,v in fs if f==9),None)
        if raw is None and s.type in(10,22):
            l=ints(fs,5); raw=np.array([x&0xffff for x in l],np.uint16).tobytes() if s.type==10 else bytes(x&255 for x in l)
        s.raw=raw
    def f32(s): return np.frombuffer(s.raw,np.float16 if s.type==10 else '<f4').astype(np.float32).reshape(s.dims)
def one(fs,k,d=None): return next((v for f,w,v in fs if f==k),d)
model=list(fields(open(sys.argv[1],'rb').read())); g=list(fields(one(model,7)))
nodes=[list(fields(v)) for f,w,v in g if f==1]; const={T(v).name:T(v) for f,w,v in g if f==5}
inp=lambda n:[v for f,w,v in n if f==1]; outp=lambda n:[v for f,w,v in n if f==2]; op=lambda n:one(n,4)
def attrs(n): return {one(a,1):a for a in (list(fields(v)) for f,w,v in n if f==5)}
constnode={}
for n in nodes:
    if op(n)==b'Constant':
        a=attrs(n).get(b'value')
        if a is not None: t=T(one(a,5)); const[outp(n)[0]]=t; constnode[outp(n)[0]]=n
alias={}
for n in nodes:   # 16-bit constants that are only widened
    if op(n)==b'Cast' and inp(n)[0] in const and const[inp(n)[0]].type==10: alias[outp(n)[0]]=inp(n)[0]
get=lambda name: const[alias.get(name,name)]
users={}
for n in nodes:
    for x in inp(n): users.setdefault(x,[]).append(n)
graph_out={one(list(fields(v)),1) for f,w,v in g if f==12}
only_scale=lambda name: all(op(u)==b'DequantizeLinear' for u in users.get(name,[])) and name not in graph_out
rename={}  # a dequantized weight that is only widened afterwards takes the name of the widened one
for n in nodes:
    if op(n)==b'DequantizeLinear':
        u=users.get(outp(n)[0],[])
        if len(u)==1 and op(u[0])==b'Cast': rename[outp(n)[0]]=outp(u[0])[0]
gone=set(rename.values())
weights=bytearray(); entries=[]; floats=0; keep=[]; inits=[]; dead=set()
def external(name,dims,count):   # a tensor whose numbers come from the unpacked weights
    global floats
    kv=lambda k,v: put([(1,2,k),(2,2,v)])
    inits.append(put([(1,0,d) for d in dims]+[(2,0,1),(8,2,name),(13,2,kv(b'location',b'w.data')),(13,2,kv(b'offset',str(floats*4).encode())),(13,2,kv(b'length',str(count*4).encode())),(14,0,1)])); floats+=count
stats=[0,0,0]
for n in nodes:
    o,i=op(n),inp(n)
    if o==b'DequantizeLinear':
        x,s=get(i[0]),get(i[1]); a=attrs(n); axis=one(a[b'axis'],3,1) if b'axis' in a else 1; block=one(a[b'block_size'],3,0) if b'block_size' in a else 0
        if axis>1<<62: axis-=1<<64
        if len(i)>2 and i[2]: z=get(i[2]); assert not any(z.raw),'zero point'
        cnt=int(np.prod(x.dims)); sc=s.f32(); bits=4 if x.type==22 else 8
        if not sc.shape or sc.size==1: kind=(1,cnt,cnt); sc=sc.reshape(-1)
        else:
            axis%=len(x.dims); inner=int(np.prod(x.dims[axis+1:])); n_ax=x.dims[axis]; kind=(inner,n_ax,block)
        # entry: bits, inner, length along the axis, block, count
        entries.append(struct.pack('<BIIII',bits,*kind,cnt)); weights+=x.raw+s.f32().astype('<f2').tobytes() if s.type==10 else x.raw+s.f32().astype('<f4').tobytes()
        if s.type!=10: entries[-1]=struct.pack('<BIIII',bits|64,*kind,cnt)
        external(rename.get(outp(n)[0],outp(n)[0]),x.dims,cnt); dead|=set(i); stats[0 if bits==4 else 1]+=1; continue
    if o==b'Cast' and (outp(n)[0] in gone or outp(n)[0] in alias and only_scale(outp(n)[0])): continue
    if o==b'Cast' and outp(n)[0] in alias:
        t=get(outp(n)[0]); cnt=int(np.prod(t.dims)) if t.dims else 1
        entries.append(struct.pack('<BIIII',16,1,cnt,cnt,cnt)); weights+=t.raw; external(outp(n)[0],t.dims,cnt); dead.add(i[0]); stats[2]+=1; continue
    keep.append(n)
used=set(x for n in keep for x in inp(n))|set(one(list(fields(v)),1) for f,w,v in g if f==12)
def sub(n): # names used inside If/Loop bodies count too
    return b''.join(v for f,w,v in n if f==5)
keep=[n for n in keep if not(op(n)==b'Constant' and outp(n)[0] not in used)]
left=[c for c in const.values() if c.name in used and c.name not in constnode]
print('4-bit',stats[0],'8-bit',stats[1],'16-bit',stats[2],'| 16-bit left:',sum(c.type==10 for c in left)+sum(1 for n in keep if op(n)==b'Constant' and const.get(outp(n)[0]) and const[outp(n)[0]].type==10),'| casts left',sum(op(n)==b'Cast' for n in keep))
g2=[(1,2,put(n)) for n in keep]+[(5,2,c.b) for c in left]+[(5,2,x) for x in inits]+[(f,w,v) for f,w,v in g if f not in(1,5,13)]
skeleton=put([(f,w,put(g2) if f==7 else v) for f,w,v in model])
data=struct.pack('<II',len(entries),floats)+b''.join(entries)+bytes(weights)
open(sys.argv[2]+'/skeleton.onnx','wb').write(skeleton); open(sys.argv[2]+'/weights.bin','wb').write(data)
for k,d in(('skeleton',skeleton),('weights',data)): print(k,len(d)//1024,'KB, zipped',len(zlib.compress(d,9))//1024,'KB')
