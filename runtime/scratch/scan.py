import re,glob,collections,sys
root='/work/references/TheAlgorithms-Seed7'
files=glob.glob(root+'/**/*.sd7',recursive=True)+glob.glob(root+'/**/*.s7i',recursive=True)
decl=set();calls=collections.Counter()
txt={}
for f in files:
    s=open(f,encoding='utf8',errors='replace').read()
    s=re.sub(r'\(\*.*?\*\)','',s,flags=re.S)
    s=re.sub(r'"(\\.|[^"\\])*"','""',s)
    s=re.sub(r'#.*','',s)
    txt[f]=s
    for m in re.finditer(r'const\s+(?:func|proc)\s+[^:]*:\s*([A-Za-z_]\w*)',s): decl.add(m.group(1))
    for m in re.finditer(r'const\s+(?:func|proc)\s+[^:]*:\s*\(?(?:in |inout |val )?[^)]*\)\s*(\w+)\s*\(',s): decl.add(m.group(1))
for f,s in txt.items():
    for m in re.finditer(r'\b([A-Za-z_]\w*)\s*\(',s):
        calls[m.group(1)]+=1
kw={'if','while','for','elsif','until','case','when','not','and','or','in','func','proc','return','is','range','to','downto','step','then','do','result','local','begin','end','repeat','const','var','else','otherwise','block','exception','catch','raise','new','struct','array','set','of','hash','ref','inout','val','out','fixLen','len','include','mod','div','rem','mdiv','times','mult','xor','key','forward'}
out=[(n,c) for n,c in calls.most_common() if n not in decl and n not in kw]
print(len(out))
print(' '.join(f'{n}:{c}' for n,c in out))
