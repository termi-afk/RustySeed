import re,glob,collections,sys
root='/work/references/TheAlgorithms-Seed7'
files=sorted(glob.glob(root+'/**/*.sd7',recursive=True)+glob.glob(root+'/**/*.s7i',recursive=True))
pat=sys.argv[1]
seen=0
for f in files:
    s=open(f,encoding='utf8',errors='replace').read().split('\n')
    for i,l in enumerate(s):
        if re.search(pat,l):
            print(f.replace(root+'/',''),i+1,l.strip()[:150]); seen+=1
            if seen>int(sys.argv[2]) : sys.exit()
