"""Build the Nava UI families from OFL variable fonts, fontTools 4.69.1."""
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
import sys,hashlib,shutil
root=Path(__file__).parent
inputs=Path(sys.argv[1])
texts=(root.parent/'src/i18n.rs').read_text(encoding="utf-8")
sources=[]
for base,name,w1,w2 in [('Manrope','Nava Sans',475,705),('Vazirmatn','Nava Farsi',455,675),('NotoSansSC','Nava Han',445,650)]:
 f=inputs/(base+'.ttf')
 sources.append(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  https://raw.githubusercontent.com/google/fonts/main/ofl/{base.lower()}/{base}%5Bwght%5D.ttf")
 shutil.copy(inputs/(base+'-OFL.txt'),root)
 for strong,wt in enumerate((w1,w2)):
  face=TTFont(f,recalcTimestamp=False)
  if base=='NotoSansSC':
   opts=subset.Options()
   opts.name_IDs=['*']
   ss=subset.Subsetter(options=opts)
   ss.populate(text=texts+'≈°×✓…•●–一二三四五六七八九十',unicodes=range(32,256))
   ss.subset(face)
  instantiateVariableFont(face,{'wght':wt},inplace=True)
  n=face['name']
  kind=['Regular','Bold'][strong]
  ps=name.replace(' ','')+'-'+kind
  n.names=[r for r in n.names if r.nameID not in [1,2,3,4,5,6,16,17,21,22,25]]
  for num,s in [(1,name),(2,kind),(3,'1.000;Nava;'+ps),(4,name+' '+kind),(5,'Version 1.000'),(6,ps),(16,name),(17,kind)]:
   n.setName(s,num,3,1,1033)
  os2=face['OS/2']
  os2.usWeightClass=700 if strong else 400
  os2.fsSelection=(os2.fsSelection & ~97)|(32 if strong else 64)
  face['head'].macStyle=strong
  upm=face['head'].unitsPerEm
  for code,glyph in face.getBestCmap().items():
   if 48<=code<=57:
    advance,bearing=face['hmtx'][glyph]
    new=round(upm*0.64)
    face['hmtx'][glyph]=(new,bearing+(new-advance)//2)
  face.save(root/(ps+'.ttf'))
  print(ps,len(face.getBestCmap()),(root/(ps+'.ttf')).stat().st_size)
(root/'inputs.txt').write_text('\n'.join(sources)+'\n',encoding='utf-8')
