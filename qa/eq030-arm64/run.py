"""Native macOS/Linux ARM64 pure numerical EQ source-slice qualification.
Exact existing baseline2/candidate3 synthetic fixture tests only: no music playback,
Spotify, device, accounts, protected content, app/runtime build, or publication.
"""
import hashlib,json,os,platform,shutil,struct,subprocess,sys
from pathlib import Path
from census_arm import census,native_header
ROOT=Path(__file__).resolve().parents[2]
HERE=Path(__file__).resolve().parent
PINS={"sound/eq/eq.blood":"e4e79e36d0159c9814f8ff493e270c47acd92bc7d3f82aabc67ccac49137791f","sound/eq/presets.blood":"336e8a35afa5b6783f80d438c73284b443527d7ec549a090165b6e7956dd23a8","sound/eq/eq_tests.blood":"9e6efad164cf701e6edbb6ec763c590ee6b094ac086bbe726d80d88ca27efb39","qa/eq030/baseline_eq_tests.fixture":"cdb5da560d3abb41548fa6f24f8df302e11fdbb27391deb19be5970a66d59871","sound/package.blood":"d96d4c1af3d99802a04a1011f40e60b682ed4552f154781f9993fa6bc71d241d","workspace.blood":"ae5f71cf07af3deafa2a7f113211606c343d53e82ed59ada6af3ccba0114e5f6","package.lock":"475c0599a51b6118e679fe8be04aa4b5a317db1d81a09f3059223262151a5bd8"}
PINS.update({
 "qa/eq030-arm64/census_arm.py":"60fb933453a9d5e0dddef6c6349734ef1daa0e4cd1d1b2b02d1ecc499ffe72b6",
 "qa/eq030-arm64/linux-profile.json":"65088aa6a9e1a1806522bcd65673791bda1c25504b71d2edb6b4c20a531bb598",
 "qa/eq030-arm64/mac-profile.json":"a25e76cded1ee90cf50364f675d44f30746fefb97f9e50693d2198a811db0fad",
})
def need(ok,msg):
 if not ok:raise RuntimeError(msg)
def sha(p):
 with Path(p).open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def pin(p,h):need(p.is_file() and not p.is_symlink() and sha(p)==h,"source pin: "+p.name)
def check():
 for name,h in PINS.items():pin(ROOT/name,h)
def run(args,env,cwd,timeout=300):
 r=subprocess.run([str(x) for x in args],cwd=cwd,env=env,capture_output=True,timeout=timeout)
 t=(r.stdout+r.stderr).decode("utf-8","replace");print(t,end="",flush=True)
 need(r.returncode==0,"command failed: "+str(args[0]));return t
def main():
 need(os.environ.get("RUNNER_ARCH")=="ARM64" and struct.calcsize("P")==8 and not sys.flags.optimize,"native ARM64 required")
 system=platform.system()
 if system=="Linux":
  target="linux-arm64";profile_name="linux-profile.json"
  need(platform.machine()=="aarch64","Linux native ARM64")
  with Path("/proc/self/exe").open("rb") as f:native_header(f.read(64),target)
 elif system=="Darwin":
  target="macos-arm64";profile_name="mac-profile.json"
  need(platform.machine()=="arm64","macOS native ARM64")
  translation=subprocess.run(["/usr/sbin/sysctl","-in","sysctl.proc_translated"],capture_output=True,text=True)
  need(translation.returncode==0 and translation.stdout.strip() in ("","0"),"Rosetta/unknown translation")
 else:raise RuntimeError("unsupported host")
 check()
 archive,work=map(lambda s:Path(s).resolve(strict=True),sys.argv[1:3])
 profile=json.loads((HERE/profile_name).read_text());tc=work/"toolchain";census(archive,target,tc,profile)
 for n in ("blood","blood-dev"):
  p=tc/n
  with p.open("rb") as f:native_header(f.read(64),target)
  if system=="Darwin":
   need(run(["/usr/bin/lipo","-archs",p],os.environ.copy(),work).strip()=="arm64","thin native ARM64 compiler")
   run(["/usr/bin/codesign","--verify","--strict",p],os.environ.copy(),work)
 cc=Path(os.environ["BLOOD_CC"]);need(cc.is_absolute() and cc.is_file(),"host Clang missing")
 compiler=tc/"blood";counts={}
 for name,fixture,count in (("baseline","qa/eq030/baseline_eq_tests.fixture",2),("candidate","sound/eq/eq_tests.blood",3)):
  d=work/name;d.mkdir();project=d/"workspace";q=project/"sound/eq";q.mkdir(parents=True)
  for n in ("eq.blood","presets.blood"):
   shutil.copyfile(ROOT/"sound/eq"/n,q/n);pin(q/n,PINS["sound/eq/"+n])
  shutil.copyfile(ROOT/fixture,q/"eq_tests.blood");pin(q/"eq_tests.blood",PINS[fixture])
  (project/"workspace.blood").write_bytes(b'Workspace { members:["sound"], toolchain:"0.0.30" }\n')
  (project/"sound/package.blood").write_bytes(b'Package { name:"sound", caps:[] }\n')
  need({p.relative_to(project).as_posix() for p in project.rglob("*") if p.is_file()}=={"workspace.blood","sound/package.blood","sound/eq/eq.blood","sound/eq/presets.blood","sound/eq/eq_tests.blood"},"unexpected inputs outside isolated EQ source")
  for n in ("home","tmp","cache"):(d/n).mkdir()
  env={"HOME":str(d/"home"),"TMPDIR":str(d/"tmp"),"PATH":str(cc.parent)+":/usr/bin:/bin:/usr/sbin",
       "BLOOD_PKG_CACHE":str(d/"cache"),"BLOOD_TOOLCHAIN":"local","BLOOD_STD_STORE":str(tc/"std-store"),"BLOOD_CC":str(cc),
       "BLOOD_OFFLINE":"1","BLOOD_NO_VERDICT_CACHE":"1","SOURCE_DATE_EPOCH":"0"}
  if system=="Darwin":
   env.update(SDKROOT=os.environ["SDKROOT"],DEVELOPER_DIR=os.environ["DEVELOPER_DIR"])
   need(Path(env["SDKROOT"]).is_dir(),"Mac SDK unavailable")
  else:need(run([cc,"-dumpmachine"],env,project).strip().startswith("aarch64"),"native target Clang")
  need(run([compiler,"--version"],env,project).strip()==profile["banner"],"compiler banner")
  run([compiler,"check","--offline"],env,project)
  results={}
  for mode in ("--dev","--release"):
   t=run([compiler,"test","--engine","native",mode,"--offline"],env,project)
   need(f"picked={count} executed={count} passed={count} failed=0 skipped=0 refused=0" in t,"unexpected exact native test census "+name)
   results["native "+mode]=count
  for n in ("eq.blood","presets.blood"):pin(q/n,PINS["sound/eq/"+n])
  pin(q/"eq_tests.blood",PINS[fixture]);counts[name]=results
 check()
 print(json.dumps({"scope":"native ARM64 Bloodify pure numerical EQ source slices only, synthetic tests, no audio device, playback, app, Spotify, accounts or publication",
   "host":system+" "+platform.machine(),"compiler":profile["banner"],"compiler_sha256":profile["members"]["blood"]["sha256"],
   "archive":profile["archive_sha256"],"store_files":profile["store_files"],"store_sha256":profile["store_sha256"],
   "baseline_ref":"9411ee40d23f37262992000145f503cd3ed8bcd1","candidate_ref":"d101dd4daa7b85112f15f220eebfb1645481334c",
   "source_sha256":{n:h for n,h in PINS.items() if n.startswith(("sound/","qa/eq030/"))},"tests":counts,"release":False},sort_keys=True))
if __name__=="__main__":main()
