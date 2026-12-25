import sys,zlib,numpy as np
a=np.fromfile(sys.argv[1],'<f4'); n=len(a); p=np.pad(a,(0,-n%128)).reshape(-1,128); s=np.abs(p).max(1)/127; s[s==0]=1
q=np.round(p/s[:,None]).astype(np.int8); err=np.sqrt(((q*s[:,None]-p)**2).mean()/(p**2).mean())
d=np.uint32(n).tobytes()+s.astype('<f4').tobytes()+q.tobytes(); open(sys.argv[2],'wb').write(d); print('tagger',n,'numbers,',len(d)//1024,'KB, zipped',len(zlib.compress(d,9))//1024,'KB, error %.2f%%'%(err*100))
