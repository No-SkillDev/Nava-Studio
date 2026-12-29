# Nava Studio 0.7.0 · Nava Engine 3.1

**Windows x64 validation build.** The packages are unsigned. The public release decision is still open. This build works without an installed copy of OBS. It uses a modified source build of libobs 33.0.3, a Rust client, Rust timing and motion code, a C graphics bridge, upstream capture modules, FFmpeg and native codecs. It retains 1,781 named libobs exports and adds nine Nava exports. It is independent of the OBS Project.

## Recording a moving game while streaming locally

Intel Core i5-12400F, 12 logical processors, NVIDIA GeForce RTX 2060 SUPER, Windows x64. Nava Studio 0.7.0, Nava Studio 0.7.0-rc.1 and OBS Studio 33.0.3 portable captured a synthetic 64-bit OpenGL paddle game with native Game Capture and capture frame limiting enabled. No personal desktop, system audio, camera or microphone was used. Each application recorded MKV and streamed simultaneously to FFmpeg on loopback. Preview was off in both applications. The game used a 1920 × 1080 client. The simple game is a controlled workload and does not model a saturated GPU.

Both applications shared one NVIDIA NVENC H.264 High encoder between outputs. Both used P4 HQ, two B-frames, no multipass, no lookahead, no AQ, two-second keyframes and Rec.709 limited-range NV12. CBR was 12,000 kbps at 60 fps and 8,000 kbps at 30 fps. Both used AAC at 160 kbps with no sound device. OBS used two AAC instances. Nava shared one. We did not change clocks, reduce frame rate, disable B-frames or use a lower-quality preset to improve a result.

| Build and frame rate | CPU | GPU 3D | GPU Video Encode | Working set | Video clock |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nava 3.1 · 60 fps | 0.784% | 11.61% | 36.27% | 210.9 MiB | 705 MHz |
| OBS 33.0.3 · 60 fps | 1.455% | 11.88% | 36.38% | 229.2 MiB | 679 MHz |
| Nava 3.1 · 30 fps | 0.483% | 5.91% | 19.09% | 209.8 MiB | 690 MHz |
| OBS 33.0.3 · 30 fps | 0.813% | 7.00% | 15.91% | 236.2 MiB | 926 MHz |

Each row averages three sequential trials with 15 Windows performance counter intervals per trial, after warm-up. CPU is main-process processor time divided by wall time and the logical processor count. The other processes including the game, helper executables and receiver are excluded. The 3D and Video Encode percentages are separate Windows GPU engine counters for the main process. They cannot be added together. The clock column averages separate asynchronous NVIDIA samples. Board power in the CSV describes the entire card. It cannot be attributed to one app.

The 60 fps order was OBS, Nava, Nava, OBS, OBS, Nava. At 30 fps the final order was Nava, OBS, OBS, Nava, Nava, OBS. Clock rates and background work varied. In this comparison Nava averaged 46% less main-process CPU time at 60 fps and 41% less at 30 fps. At 60 fps both GPU differences were much smaller than the spread of repeated measurements. At 30 fps Video Encode was 3.18 percentage points higher for Nava, with a video clock averaging 690 MHz versus 926 MHz. The target of consistently lower GPU Encode at equal quality has not been met. 3D was lower on average for both final game settings. These percentages do not quantify whole-system power savings. A single hardware configuration and three trials do not establish a general advantage. A lower Video Encode percentage can also reflect a higher video clock. 

### Earlier trials with Engine 3.0

These are separate, earlier sessions. The 30 fps comparison also preceded the final change to the probe readback delay. A further 30 fps series was interrupted before all trials were complete. We restarted that entire series with 3.1 and kept the earlier completed comparison below. They remain in the data set and are not pooled with the final binary.

| Build | CPU | GPU 3D | GPU Video Encode | Working set | Video clock |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nava 3.0 test · 60 fps | 0.719% | 13.42% | 36.06% | 211.2 MiB | 683 MHz |
| Nava RC1 · 60 fps | 0.722% | 16.52% | 35.14% | 210.8 MiB | 724 MHz |
| OBS 33.0.3 · 60 fps | 1.362% | 12.47% | 37.08% | 228.8 MiB | 675 MHz |
| Nava 3.0 test · 30 fps | 0.449% | 7.39% | 18.11% | 197.2 MiB | 715 MHz |
| Nava RC1 · 30 fps | 0.680% | 7.89% | 16.01% | 210.9 MiB | 775 MHz |
| OBS 33.0.3 · 30 fps | 0.836% | 7.67% | 15.71% | 261.6 MiB | 819 MHz |

The early Nava build had **higher** Video Encode than OBS. Its first recording logged six frames of rendering lag. The second RC1 recording logged two. The first Nava trial ran at a mean 580 MHz video clock compared with 983 MHz for the first OBS trial. A test-fixture compile also overlapped part of the second OBS trial. These differences are reasons to repeat the test. They do not prove a specific cause.

## Integrity of the outputs

Both files decoded for all 12 final game trials. In every trial, the MKV and incoming FLV contained at least 704 consecutive identical H.264 packets at 30 fps or 1404 at 60 fps. The file and the stream start and stop at different times. Matching is measured only over the common interval. All 179 sampled intervals showed movement in each file.

A movement check used ten samples per second over seconds 4–22, excluding setup. The game and recorder were started separately in each trial. Consecutive movement and matching timestamps cannot rule out every repeated image. Identical encoded packets within one session confirm sharing, and do not establish visual equivalence between runs of different applications.

In a separate 1080p60 fixture, both programs were given the same 1920 × 1080 bitmap. A regression in the previous Nava build cropped the composition to its upper left after leaving the 256 × 144 idle canvas. Scene bounds are now supplied relative to the live canvas when the scene item is inserted. For seconds 4–6, all 120 decoded frames of the final Nava recording matched OBS by SHA-256. FFmpeg SSIM against the reference converted to limited-range BT.709 was 0.991643 for both (previous Nava crop 0.823184). This applies to the single still fixture only. The new build reported 1,889 cached presentations during the entire local run. In this single still test, the main-process 3D readings were 16.01% for Nava and 11.76% for OBS, and Video Encode was 35.46% and 39.89% respectively. Clock rates differed (700 vs 628 MHz). The saved rendering work did not guarantee a lower 3D reading.

Use verification/check_summary.py to recompute the tables. The CSV files runs and samples contain the final 60 fps trials, the -30 suffix denotes the final 30 fps comparison, and -pre30 and -pre60 mark the preliminary runs. The clocks and packets files cover all four sets. FrameWarnings counts log messages. One warning may cover several frames or refer to the same event on both outputs. Some runs log missing encoder timing metadata when the first output closes. No rendering, encoding or network drop warnings appeared in the 12 final benchmark logs. Five of six Nava MKVs and three of six complete live captures showed a longer final presentation interval. The longest interval was 100 ms at 30 fps and 50 ms at 60 fps. All irregularities in those files were at the final interval, consistent with closing in the middle of a reordered group of frames. This does not establish a definitive cause. No interior timestamp gaps exceeded the 1.1 ms tolerance in those six pairs. The matching packet table counts only the overlap, so its live column can also end at the recording cutoff. Playback at the exact stop boundary needs further testing.

## Engine and recovery

Engine 3.1 caches the GPU-converted NV12 surface only for a single built-in still with no camera or caption. A Rust generation counter invalidates the cache before any scene change. The normal D3D copy path delivers a new timed frame to NVENC on every output tick. Game, camera, window, desktop, custom picture, multi-layer and software encoding paths never use this cache. At high output rates the separate preview uses a phase accumulator to present up to 60 fps. A hidden preview does no display presentation. This does not cap output fps.

Rust now counts late wakeups on the original video time grid. Missed intervals remain visible in the statistics. Timer failure falls back to native clock waiting. For an unlayered game the probe reuses the rendered canvas. When other video layers could hide a frozen game the probe reads the selected source alone. Rust compares RGB while packing the previous sample into persistent storage, ignoring alpha, row padding and small differences. Only a 64 × 36 sample is read back. These samples stay in memory.

The normal sample interval is 240 ms and slows to 480 ms after four changes. Readback is scheduled separately after 50 ms, on a later video tick. A replacement candidate is checked every 120 ms. These intervals affect the freeze detector only. Six unchanged intervals start verification of the same window. Movement of the primary cancels the check. The replacement needs repeated changes and both providers must report the same title, class and executable at handover. The base scene item can then be exchanged without restarting the outputs. A fallback never selects the desktop.

In the earlier 3.0 regression a separate test engine deliberately held one OpenGL game frame after eight seconds while the actual window kept moving. Both recorded and live outputs showed a 5.0 s hold before the readback change and a 3.8 s hold afterwards, sampled at 10 Hz. The historical RC1 test measured about 4.2 s. In the 3.0 retest both outputs showed movement in all of the last 40 intervals. The log still reported two frames of rendering lag on both outputs and two skipped frames during encoding. These counts can overlap. Recovery cannot restore the missed frames. This test addresses one symptom. Intermittent freezes can have other causes. Protected or minimized windows, duplicate titles, unsupported games, geometry changes or a stalled renderer can block recovery.

## Additional checks

- 87 Rust application tests and 11 engine tests passed. Rust formatting, Clippy with warnings denied and the engine identity test passed. Three tests cover the packet comparison utility.
- The 3.1 build reproduced the recovery result in an isolated instrumented engine. Both outputs showed a 3.8 s interruption, then movement in all 40 final comparisons, with two frames of rendering lag and two skipped frames reported. The release library contains no test fault.
- Native Game Capture with the synthetic Direct3D 11 and Vulkan fixtures produced moving, decodable MKV and local RTMP video at 1080p60. These short sessions and the OpenGL trials do not cover protected games.
- The 60-second switching test decoded both files, verified audio and video sharing and rendered controls in all eight languages. Both outputs contained the expected 20 scene transitions. The automated framing check rejected the cropped build and accepted both fixed outputs.
- Short dual-output checks with a synthetic tone and the audio filter chain decoded at 1080p60, 1440p120 and 2160p60 on NVENC. A separate 1080p60 session used CQP 20 recording and CBR live video, starting the stream first. Each second output continued when the first one stopped. These high-resolution tests used the built-in scenes. They do not predict performance during high-resolution gameplay.
- A local TLS listener with an untrusted certificate was rejected. The dummy stream key was absent from the saved preferences. Four audio output and two input choices were enumerated. The audio checks did not record personal sound.

## Open before public release

A multi-hour session requires its own test on the distribution. Check sustained motion under real game load as well. Verify on a clean Windows x64 system, 32-bit games, commercial games and other GPUs, including AMD and Intel systems. The upstream Windows capture module can update shared files in ProgramData. The 32-bit component was locked on this host and was not manually replaced. Verify real microphone and desktop sound, loss and restoration of audio devices, and a private end-to-end live service with trusted TLS and network interruptions. Review distribution rights and source delivery for all bundled components, sign the packages and repeat verification after signing. No public upload was performed.
