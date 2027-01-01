# Bloodify: Blood 0.0.30 native numerical EQ evidence

This is component-only test evidence from the public owner fork. It is not a
release, full application build, package migration, or playback/device test.

## Exact base and candidate

- Baseline: upstream Windows source at `9411ee40d23f37262992000145f503cd3ed8bcd1` (2 synthetic tests).
- Candidate: `d101dd4daa7b85112f15f220eebfb1645481334c` (3 synthetic tests).
- Existing prior Windows experiment: `30d6bf4586a2c978f9812e32a3b6e1073221faf3`.
- Native ARM64 extension: `7cb701061041f80099cd29560cc7477a18df6e88`.
- Compiler release: [official Blood v0.0.30](https://github.com/anomalyco/blood/releases/tag/v0.0.30).

All three native hosts tested identical pinned EQ/preset bytes and the same
baseline and candidate test fixtures. The runners used isolated, temporary
workspaces with an empty capability list, offline compiler checks, and both
native development and native release optimization modes. The actual original
workspace and package manifests remained unchanged and hash-checked.

## Observed native results

| Host | Exact compiler banner suffix (store #0a10e4f8) | Baseline dev / release | Candidate dev / release | Actual receipt |
|---|---|---|---|---|
| Windows x86_64 | #29ac5249 | 2/2, 2/2 | 3/3, 3/3 | [run 53091118100, job 164402654124](https://github.com/JukeNews/bloodify/actions/runs/53091118100/job/164402654124) |
| Linux ARM64 | #a0f93d20 | 2/2, 2/2 | 3/3, 3/3 | [run 53102833832, job 164439429271](https://github.com/JukeNews/bloodify/actions/runs/53102833832/job/164439429271) |
| macOS ARM64 | #76630ce8 | 2/2, 2/2 | 3/3, 3/3 | [run 53102833832, job 164439429087](https://github.com/JukeNews/bloodify/actions/runs/53102833832/job/164439429087) |

All 30 selected executions passed: 10 per native host, with zero failed,
skipped, or refused tests. This is five selected baseline/candidate fixture
runs per optimization mode, not 30 distinct test functions.

Windows checked AMD64 native process identity with IsWow64Process2, compiler
archive and executable digests, standard-store census and Authenticode.
Linux checked native AArch64 process/compiler ELF and Clang target.
macOS checked native arm64, no Rosetta translation, thin Mach-O compiler and
strict code-signature verification.

## Source SHA-256 pins

| Repository path | SHA-256 |
|---|---|
| sound/eq/eq.blood | e4e79e36d0159c9814f8ff493e270c47acd92bc7d3f82aabc67ccac49137791f |
| sound/eq/presets.blood | 336e8a35afa5b6783f80d438c73284b443527d7ec549a090165b6e7956dd23a8 |
| qa/eq030/baseline_eq_tests.fixture | cdb5da560d3abb41548fa6f24f8df302e11fdbb27391deb19be5970a66d59871 |
| sound/eq/eq_tests.blood | 9e6efad164cf701e6edbb6ec763c590ee6b094ac086bbe726d80d88ca27efb39 |
| sound/package.blood | d96d4c1af3d99802a04a1011f40e60b682ed4552f154781f9993fa6bc71d241d |
| workspace.blood | ae5f71cf07af3deafa2a7f113211606c343d53e82ed59ada6af3ccba0114e5f6 |
| package.lock | 475c0599a51b6118e679fe8be04aa4b5a317db1d81a09f3059223262151a5bd8 |

Official compiler SHA-256:

- Windows x64: `b140ce823490fffd26022b20d885490147b599a667d5eb3be40050dd8a7fad71`
- Linux ARM64: `6619fcfba4e84a667992238244ff1f5ee4976969926751c405ee6ff948d14f4e`
- macOS ARM64: `f2e9986967b3ada0822e812c0e2bb3642258170ad10f06b35ed996df7ad625c8`

Archive and standard-store census pins are in the unchanged experiment
profiles, linked from the exact commits above.

## Coverage boundary

The fixtures cover numerical EQ behavior, limiter and candidate stereo/packet
isolation assertions only. No music, media assets, Spotify access, account
credentials, real audio device, playback, application/runtime build, VM test
claim, package migration or publication is included. Linux x86_64 is not
claimed by this three-host ledger. Native Windows ARM64 has no official
v0.0.30 release compiler archive. The development and release *optimization
modes* do not imply an application release. A full application release and
upstream integration remain separate, unqualified activities.
