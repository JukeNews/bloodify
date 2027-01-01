"""Bloodify .30 synthetic EQ source-slice test, no device or Spotify."""
import ctypes,hashlib,json,os,platform,shutil,struct,sys
from pathlib import Path
from stage030 import stage,sha,need,run
ROOT=Path(__file__).resolve().parents[2]
PINS={"sound/eq/eq.blood":"e4e79e36d0159c9814f8ff493e270c47acd92bc7d3f82aabc67ccac49137791f","sound/eq/presets.blood":"336e8a35afa5b6783f80d438c73284b443527d7ec549a090165b6e7956dd23a8","sound/eq/eq_tests.blood":"9e6efad164cf701e6edbb6ec763c590ee6b094ac086bbe726d80d88ca27efb39","qa/eq030/baseline_eq_tests.fixture":"cdb5da560d3abb41548fa6f24f8df302e11fdbb27391deb19be5970a66d59871","sound/package.blood":"d96d4c1af3d99802a04a1011f40e60b682ed4552f154781f9993fa6bc71d241d","workspace.blood":"ae5f71cf07af3deafa2a7f113211606c343d53e82ed59ada6af3ccba0114e5f6","package.lock":"475c0599a51b6118e679fe8be04aa4b5a317db1d81a09f3059223262151a5bd8"}
# Workspace digest is checked against exact public blob; no old pin modified.
def check():
 for n,h in PINS.items():need(sha(ROOT/n)==h,"source/manifest digest differs: "+n)
def main():
 need(os.name=="nt" and platform.machine().lower() in ("amd64","x86_64") and struct.calcsize("P")==8,"native x64 runner")
 a,b=ctypes.c_ushort(),ctypes.c_ushort();k=ctypes.WinDLL("kernel32",use_last_error=True);k.GetCurrentProcess.restype=ctypes.c_void_p;k.IsWow64Process2.argtypes=[ctypes.c_void_p,ctypes.POINTER(ctypes.c_ushort),ctypes.POINTER(ctypes.c_ushort)]
 need(k.IsWow64Process2(k.GetCurrentProcess(),ctypes.byref(a),ctypes.byref(b)) and a.value==0 and b.value==0x8664,"not native AMD64")
 check()
 archive,tc,scratch=map(Path,sys.argv[1:4]);profile=json.loads(Path(__file__).with_name("full-census.json").read_text());stage(archive,tc,profile)
 for name in profile["profile"]["exe"]:
  script=scratch/"verify-signature.ps1";script.write_text("param([string]$p) $s=Get-AuthenticodeSignature -LiteralPath $p; if ($s.Status -ne 'Valid' -or !$s.TimeStamperCertificate -or $s.SignerCertificate.Subject -notmatch 'Anomaly Innovations') { exit 1 }; Write-Output 'Official signed compiler trust PASS'",encoding="utf-8")
  run(["pwsh","-NoProfile","-File",script,tc/name],os.environ.copy(),scratch)
 allowed={"PATH","SYSTEMROOT","WINDIR","COMSPEC","PATHEXT","INCLUDE","LIB","LIBPATH","PROGRAMFILES","PROGRAMFILES(X86)","PROGRAMW6432","SYSTEMDRIVE","VSINSTALLDIR","VCINSTALLDIR","VCTOOLSINSTALLDIR","WINDOWSSDKDIR","WINDOWSSDKVERSION","UNIVERSALCRTSDKDIR","UCRTVERSION"}
 envbase={n.upper():v for n,v in os.environ.items() if n.upper() in allowed}
 compiler=tc/"bin/blood.exe";counts={}
 for name,fixture,count in (("baseline","qa/eq030/baseline_eq_tests.fixture",2),("candidate","sound/eq/eq_tests.blood",3)):
  d=scratch/name;d.mkdir();work=d/"workspace";q=work/"sound/eq";q.mkdir(parents=True)
  for n in ("eq.blood","presets.blood"):shutil.copyfile(ROOT/"sound/eq"/n,q/n)
  shutil.copyfile(ROOT/fixture,q/"eq_tests.blood")
  (work/"workspace.blood").write_bytes(b'Workspace { members:["sound"], toolchain:"0.0.30" }\n')
  (work/"sound/package.blood").write_bytes(b'Package { name:"sound", caps:[] }\n')
  for n in ("home","tmp","cache"):(d/n).mkdir()
  env=envbase.copy();env.update(HOME=str(d/"home"),USERPROFILE=str(d/"home"),LOCALAPPDATA=str(d/"home"),APPDATA=str(d/"home"),TEMP=str(d/"tmp"),TMP=str(d/"tmp"),BLOOD_PKG_CACHE=str(d/"cache"),BLOOD_TOOLCHAIN="local",BLOOD_STD_STORE=str(tc/"share/blood/std-store"),BLOOD_CC=os.environ["BLOOD_CC"],BLOOD_OFFLINE="1",BLOOD_NO_VERDICT_CACHE="1",SOURCE_DATE_EPOCH="0")
  need(run([compiler,"--version"],env,work).strip()==profile["expected_upstream_banner"],"compiler banner")
  run([compiler,"check","--offline"],env,work)
  for mode in ("--dev","--release"):
   t=run([compiler,"test","--engine","native",mode,"--offline"],env,work)
   need(f"picked={count} executed={count} passed={count} failed=0 skipped=0 refused=0" in t,"unexpected native test census")
  counts[name]=count
 check()
 print(json.dumps({"scope":"native Windows x64 Bloodify EQ source slices only; no audio device or app","compiler":profile["expected_upstream_banner"],"archive":profile["profile"]["archive_sha256"],"store":profile["store"],"host_machine":hex(b.value),"baseline_native_each":counts["baseline"],"candidate_native_each":counts["candidate"],"release":False},sort_keys=True))
if __name__=="__main__":main()
