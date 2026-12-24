import re, glob, collections, os

ROOT='/work/references/TheAlgorithms-Seed7'
SEED='/work/references/seed7'

def strip_comments_strings(s):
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
    return names

lib_decls={}
for f in glob.glob(SEED+'/lib/*.s7i')+glob.glob(SEED+'/lib/*.sd7'):
    code=strip_comments_strings(open(f,encoding='utf8',errors='replace').read())
    lib_decls[os.path.basename(f)]=find_decls(code)

algo_decls={}
calls=collections.Counter()
per_file_unresolved=collections.Counter()
include_use=collections.defaultdict(set)
all_decls=set()
KW=set('if while for elsif until case when not and or func proc return is range to downto step then do result local begin end repeat const var else otherwise block exception catch raise new struct array set of hash ref inout val out fixLen len include mod div rem mdiv times mult xor key forward in'.split())
for f in glob.glob(ROOT+'/**/*.sd7',recursive=True)+glob.glob(ROOT+'/**/*.s7i',recursive=True):
    raw=open(f,encoding='utf8',errors='replace').read()
    incl=set(re.findall(r'include\s+"([^"]+)"', raw))
    code=strip_comments_strings(raw)
    decls=find_decls(code)
    all_decls |= decls
    for m in re.finditer(r'\b([A-Za-z_]\w*)\s*\(', code):
        name=m.group(1)
        if name in KW: continue
        calls[name]+=1
        if name not in decls:
            ilib=[l for l in incl if l in lib_decls and name in lib_decls[l]]
            if ilib:
                include_use[name].add(ilib[0])
            else:
                per_file_unresolved[(os.path.relpath(f,ROOT),name)]+=1

print("=== stdlib builtins referenced ===")
for name,c in sorted(calls.items(), key=lambda x:-x[1]):
    if name in include_use:
        print(f"{name}\t{c}\t{sorted(include_use[name])[0]}")
print("=== unresolved ===")
uc=collections.Counter()
for (f,n),c in per_file_unresolved.items():
    uc[n]+=1
print(sorted(uc.items(), key=lambda x:-x[1]))
print("--- sample per file ---")
for (f,n),c in sorted(per_file_unresolved.items())[:120]:
    print(f,n,c)
