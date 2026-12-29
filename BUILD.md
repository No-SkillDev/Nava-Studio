# Rebuild Nava Engine 3.1 and Nava Studio 0.7.0

Use the source ZIP in a fresh, writable short directory on Windows x64. Keep paths short for the upstream OBS tree. Run these commands from the directory containing Cargo.toml. The engine is a GPL-2.0-or-later modification of OBS Studio libobs 33.0.3. See LICENSE, licenses/OBS-AUTHORS, licenses/OBS-COPYING, the dependency notices and individual source headers. This build is independent of the OBS Project.

## Toolchain used

PowerShell 7, Python 3.12 with pefile 2024.8.26, Zig 0.14.1 (Clang and Windows GNU linker), and native rustc/cargo 1.100.1 for x86_64-pc-windows-gnu with rust-lld. Use a Windows GNU Rust toolchain as the active toolchain for both rustc and cargo. No separate installation of OBS is needed. The Rust client uses the included compiled Windows resource in assets/Nava.res.

## Rebuild

Set ZIG to the full executable path if Zig is not on PATH. The included OBS and Jansson source ZIPs and the two binary input ZIPs are hash checked. The fetch option downloads missing inputs from the URLs in engine/prepare.py, including the official Windows OBS 33.0.3 bundle and matching OBS dependencies. For local builds place all four ZIPs under engine and omit --fetch. Cargo needs the crates pinned in Cargo.lock. The source archive includes the 14 Windows GNU build inputs under crates for reference. Cargo can also fetch them from the registry.

~~~powershell
$ErrorActionPreference = 'Stop'
$env:PYTHONUTF8 = '1'
$env:ZIG = (Get-Command zig.exe).Source
$rustbin = "$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin"
$env:PATH = "$rustbin;$rustbin\self-contained;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'rust-lld'
$env:RUSTFLAGS = '-Clinker-flavor=ld.lld -Clink-self-contained=yes'
python engine/prepare.py --fetch
if ($LASTEXITCODE) {throw 'Input verification failed'}
python engine/build.py clean
if ($LASTEXITCODE) {throw 'Engine compile failed'}
python engine/stage.py .
if ($LASTEXITCODE) {throw 'Runtime staging failed'}
python engine/identity.py runtime/bin/64bit/obs.dll
if ($LASTEXITCODE) {throw 'Identity check failed'}
rustc --edition=2021 --test engine/pacing.rs -o engine/out/pacing-test.exe
& ./engine/out/pacing-test.exe
cargo test --locked
cargo build --release --locked
if ($LASTEXITCODE) {throw 'Client build failed'}
Copy-Item target/release/nava.exe Nava.exe
& ./Nava.exe --check "$pwd\smoke" --cpu
~~~

Use a clean source extraction for prepare and stage. Build.py applies the changes under engine/src/obs-studio-33.0.3/libobs. Review engine/libobs.patch for the same changes as a diff. The patch is for inspection only. Do not apply twice. The named source manifest is derived from upstream CMake lists, with Windows-specific additions in build.py. Only the libobs binary is replaced. Its name must remain obs.dll because the upstream modules link to that name. Original graphics, capture, FFmpeg and encoder binaries are staged from the pinned OBS distribution. A matching export set is checked in stage.py and a native identity function is checked in identity.py. The release manifest in the portable archive describes that exact binary distribution only.

## Release package

Build the engine in a clean source extraction. The preparation script verifies the two included source ZIPs and the two download inputs against engine/build.py. Keep the upstream and crates directories in the extracted source tree. The licenses/upstream.txt manifest records 26 upstream inputs. Third party binaries in the runtime come from the upstream Windows package, except the rebuilt obs.dll. This work does not replace FFmpeg or Windows capture modules. The libobs patch is accompanied by engine/probe.c, engine/dispatch.rs, engine/motion.rs and engine/pacing.rs. The Rust client makes the recovery decision in src/recovery.rs and handles source lifetimes in src/engine.rs.

Run python assets/resource.py before cargo build if Windows resources change. A release packaging script is included as package.py. Run it from the source directory after stage and cargo build. It checks hashes of the upstream source archives, writes verification/runtime.sha256 and produces sibling ZIPs and SHA256 checksums. Set the ISCC environment variable to a trusted Inno Setup 6 compiler to build a per-user Windows installer as well. This process does not apply a digital signature. Rebuilding can change binary IDs.

## Diagnostics

Use engine/bench.ps1 -Root . -Data .\new-results from PowerShell to compare two sequential local synthetic NVENC recording runs on a compatible machine. This leaves local recordings under new-results. The NAVA_LEGACY_WAIT environment variable disables the new timer while present. Remove it to use the normal path. Unsupported timer creation or a failed wait falls back automatically. See REPORT.md for test scope.

## Testing movement

The source under verification/Rally is a synthetic OpenGL game. Build it with cargo build --release --locked --manifest-path verification/Rally/Cargo.toml. Use --bench for a 60-second run with its 1920 × 1080 client aligned to the display. Start the game before selecting Nava Rally Test with Game Capture. Record and stream for 25 seconds or longer to an isolated loopback receiver. Disable personal capture inputs before recording. Run python verification/check_rally.py PATH_TO_FFMPEG CLIP.mkv LIVE.flv on the two local files.

The separate regression fixture held one real game frame after eight seconds of source rendering. The fixture was used only in the test build. Run verification/check_recovery.py on that specific type of recording to verify both the frozen span and resumed motion. Its timing assumptions are unsuitable for other clips. The normal executable does not synthesize faults.

## Additional local checks

To compile the two additional synthetic games, use the same Zig executable and unpacked dependency set as the main build. Compile and run one at a time. Both windows use the Nava Rally Test title and rallytest.exe name. They close after about 70 seconds. No display or microphone input is needed.

~~~powershell
New-Item -ItemType Directory -Force dx11, vulkan
& $env:ZIG cc -target x86_64-windows-gnu -O2 -mwindows verification/gfx.c -ld3d11 -ldxgi -luuid -luser32 -o dx11/rallytest.exe
& $env:ZIG cc -target x86_64-windows-gnu -O2 -mwindows verification/gfx.c -DUSE_VULKAN -Iengine/deps/include engine/deps/lib/vulkan-1.lib -luser32 -o vulkan/rallytest.exe
~~~

For a short local game run, use a unique trial name. Run verification/measure.ps1 -Target PROCESS_ID -Label TRIAL_NAME -NvidiaClocks in a writable directory once both outputs are active. Omit -NvidiaClocks on machines without nvidia-smi. The main process and GPU counters are sampled for 15 intervals. The optional second CSV is for a single NVIDIA GPU. Its six columns give video and graphics clocks in MHz, board-wide encoder and GPU percentages, board watts and power state. The clock samples are asynchronous. Use the same sample counts, receiver, game scene and process settings on both applications.

For a pair of finished shared-encoder Rally clips run python verification/check_shared.py PATH_TO_FFMPEG CLIP.mkv LIVE.flv 60. Replace 60 with 30 for a 30 fps test. This checks for at least 18 seconds of consecutive identical video packet data across both outputs. It reports gaps in sorted presentation timestamps over that overlap. The helper is meant for short local test captures only. It cannot verify perceptual quality.

In a freshly extracted binary package, run verification/Test-Nava.ps1 -FFmpegPath PATH_TO_FFMPEG followed by verification/Test-Stream.ps1 -FFmpegPath PATH_TO_FFMPEG -Reverse -Endurance. The latter requires free loopback port 19359 and runs for about one minute. Both helpers write diagnostic files to a new temporary directory. They do not connect to a streaming account.

## Regression and endurance checks

For the completed media in the directory printed by the scene-switch test, run the following. Substitute the FFmpeg executable and the two local paths. The script compares a reduced version of the decoded images with the packaged artwork. It checks the entire view above the caption and rejects a stuck or cropped composition.

~~~powershell
python -I verification/check_scenes.py PATH_TO_FFMPEG CLIP.mkv LIVE.flv --switches 20
python -I verification/check_summary.py
~~~

To test an extended session, run verification/Test-Stream.ps1 -FFmpegPath PATH_TO_FFMPEG -SoakSeconds 7200 from an extracted Windows package. Choose a value from 1 to 7200 for a shorter check. This mode uses one bundled image, a shared encoder, 1080p30 at 2,500 kbps and a local RTMP receiver. It stores both synthetic outputs and diagnostic logs in a fresh temporary directory. A two-hour session can use approximately 5 GB of disk, in addition to the time needed to decode both files. Run it separately from the scene-switch test. No streaming key, system audio, microphone or game account is needed.

Engine 3.1 requires its matching obs.dll. The Rust frame planner is compiled into that library alongside pacing and motion detection. A still frame may be reused only for a single GPU NV12 output canvas with no independent raw consumer and with the same active scene generation. The reuse counter in test.log counts render decisions, not dropped frames. Each output keeps its configured time base. The display preview has an independent presentation limit of 60 fps.

For the framing test against another encoder, put the same 1920 × 1080 BMP in each input directory. Name it dusk.bmp for Nava. Use --check PATH --fixture --baseline --dual --shared --mode=1080,60,12000,0 with a loopback listener at rtmp://127.0.0.1:19359/live/test. The comparison used one still scene and the same settings in OBS. Test the decoded results with verification/check_scenes.py PATH_TO_FFMPEG CLIP.mkv LIVE.flv --reference PATH_TO_BMP. Use FFmpeg framehash with SHA-256 on decoded video from second four for 120 frames for the lossless comparison between decoded frames. This does not imply lossless H.264 encoding.
