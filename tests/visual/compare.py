from pathlib import Path
import numpy as np
from PIL import Image
import json
root=Path.cwd()
ids={"light":["47da95276a824c739ca782427a8b2b83","00b5cf3d34f54ea78f37ea69caedf46e","f6d89bffd8a949eab682d5473d49e497","38b19248f2d6414eb414bc532aaddd66"],"dark":["fe611d5756304c55a2cbc4a1b1cd691e","1d460d2a09d045b289a15ba91bd4139d","ecaf6d5f54214ce49d13248971a583ff","1ea557bbf88b42c0ba15e761d59243df"]}
k=np.exp(-(np.arange(11)-5)**2/(2*1.5**2));k/=k.sum()
def blur(a):
 a=np.pad(a,((5,5),(5,5),(0,0)),mode="reflect")
 a=np.apply_along_axis(lambda v:np.convolve(v,k,mode="valid"),0,a)
 return np.apply_along_axis(lambda v:np.convolve(v,k,mode="valid"),1,a)
def ssim(a,b):
 ma,mb=blur(a),blur(b);va=blur(a*a)-ma*ma;vb=blur(b*b)-mb*mb;cov=blur(a*b)-ma*mb
 return ((2*ma*mb+6.5025)*(2*cov+58.5225))/((ma*ma+mb*mb+6.5025)*(va+vb+58.5225))
assert abs(ssim(np.ones((20,20,3))*80,np.ones((20,20,3))*80).mean()-1)<1e-9
results=[]
for theme in ids:
 for i,id in enumerate(ids[theme]):
  ref=root/"design/stitch/3808869450342199853"/("light-minimal" if theme=="light" else "minimal")/f"step-{i+1}-{id}"/"screenshot.jpg"
  cur=root/f"docs/screenshots/ui-v0.1.1/{theme}-{i+1}.png"
  a=np.asarray(Image.open(ref).convert("RGB").resize((1280,1024),Image.Resampling.LANCZOS),dtype=float)
  b=np.asarray(Image.open(cur).convert("RGB").resize((1280,1024),Image.Resampling.LANCZOS),dtype=float)
  score=ssim(a,b).mean(axis=2)
  x0,x1=[(204,1076),(140,1140),(256,1024),(208,1072)][i]
  y1=[880,850,740,870][i]
  row={"screen":f"{theme}-{i+1}","full_ssim":round(float(score.mean()),4),"content_ssim":round(float(score[88:y1,x0:x1].mean()),4)}
  results.append(row);print(row)
(root/"docs/screenshots/ui-v0.1.1/ssim.json").write_text(json.dumps(results,indent=2),encoding="utf-8")
