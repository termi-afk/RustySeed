import re, glob, collections, os
ROOT='/work/references/TheAlgorithms-Seed7'
SEED='/work/references/seed7'
def strip_cs(s):
    out=[]; i=0; n=len(s)
    while i<n:
        if s.startswith('(*',i):
            depth=1; i+=2
            while i<n and depth>0:
                if s.startswith('(*',i): depth+=1; i+=2
                elif s.startswith('*)',i): depth-=1; i+=2
                else: i+=1
            out.append(' ')
        elif s[i]=='"':
            i+=1
            while i<n:
                if s[i]=='\\': i+=2
                elif s[i]=='"': i+=1; break
                else: i+=1
            out.append(' "" ')
        elif s[i]=='#':
            while i<n and s[i]!='\n': i+=1
        else:
            out.append(s[i]); i+=1
    return ''.join(out)
def find_decls(code):
    names=set()
    for m in re.finditer(r'\b(?:func|proc)\b', code):
        seg=code[m.end():m.end()+400]
        m2=re.search(r':\s*(?:[A-Za-z_]\w*\s*\.\s*)*([A-Za-z_]\w*)', seg)
        if m2: names.add(m2.group(1))
    for m in re.finditer(r'\b(?:var|const)\s+(?:func\s+|proc\s+)?[^;:]*?:\s*(?:[A-Za-z_]\w*\s*\.\s*)*([A-Za-z_]\w*)', code):
        names.add(m.group(1))
    for m in re.finditer(r'\btype\s*:\s*([A-Za-z_]\w*)', code):
        names.add(m.group(1))
    return names
# all stdlib decls
stdlib_names=set()
for f in glob.glob(SEED+'/lib/*.s7i'):
    stdlib_names |= find_decls(strip_cs(open(f,encoding='utf8',errors='replace').read()))
# local includes
localfiles=glob.glob(ROOT+'/**/*.s7i',recursive=True)
local_decls={os.path.basename(f):find_decls(strip_cs(open(f,encoding='utf8',errors='replace').read())) for f in localfiles}
print("local libs:", {k:len(v) for k,v in local_decls.items()})
local_names=set()
for v in local_decls.values(): local_names|=v
calls=collections.Counter()
unres=collections.Counter()
KW=set('if while for elsif until case when not and or func proc return is range to downto step then do result local begin end repeat const var else otherwise block exception catch raise new struct array set of hash ref inout val out fixLen len include mod div rem mdiv times mult xor key forward in'.split())
for f in glob.glob(ROOT+'/**/*.sd7',recursive=True):
    raw=open(f,encoding='utf8',errors='replace').read()
    incl=set(re.findall(r'include\s+"([^"]+)"', raw))
    code=strip_cs(raw)
    decls=find_decls(code)
    inc_decls=set()
    for i in incl:
        if i in local_decls: inc_decls|=local_decls[i]
    for m in re.finditer(r'(?<![\w.])([A-Za-z_]\w*)\s*\(', code):
        name=m.group(1)
        if name in KW or name in decls or name in inc_decls: continue
        calls[name]+=1
        if name not in stdlib_names:
            unres[name]+=1
print("=== calls not local/inc and NOT stdlib-declared ===")
print(sorted(unres.items(), key=lambda x:-x[1])[:150])
print("=== calls resolved to stdlib (sorted) ===")
print([ (n,c) for n,c in calls.most_common() if n in stdlib_names])
