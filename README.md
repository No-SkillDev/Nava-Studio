<div align="center">

<img src="nava-mark.png" alt="" width="76" height="76">

# Nava Studio

**Record your screen. Stream your game. Do both with one encoder.**

A native Windows app built with Rust and a customized libobs runtime. No separate OBS installation required.

[**Get Nava Studio 0.7.0 →**](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0)　 · 　[Build guide](BUILD.md)　 · 　[Test results](REPORT.md)　 · 　[Report an issue](https://github.com/No-SkillDev/Nava-Studio/issues)

Windows 10 / 11 x64　 · 　Pre-release　 · 　Nava Engine 3.1　 · 　[GPL-2.0-or-later](LICENSE)

</div>

---

> [!IMPORTANT]
> **Installing on Windows?** Version 0.7.0 is unsigned. SmartScreen may say “Windows protected your PC” because it does not recognize the app. That message alone does not mean a virus was found.
>
> If Microsoft Defender reports a threat, stop the installation and leave the file quarantined. Keep protection enabled. See the [release notes](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0) for file verification and reporting steps.

## Your first session

| 01　Choose a source | 02　Check audio | 03　Record or go live |
| :--- | :--- | :--- |
| Open **Nava Studio 0.7** from Start. Pick a game, window or display and check the preview. | Desktop audio starts enabled. Turn on the microphone if you want your voice in the mix. | Select **Record** for a short test. Play it back before choosing **Go live**. |

For streaming, enter the server URL and stream key separately. Prefer RTMPS and keep the key private.

## Capture and performance

- **One encode, two outputs.** When recording and streaming settings match, both outputs can share one H.264 encoder. Use separate encoding for independent recording quality.
- **Hardware or CPU encoding.** Choose NVIDIA NVENC or x264. The preview refreshes at up to 60 fps independently of the output frame rate.
- **Game Capture recovery.** If a game stalls, Nava can switch to the matching window. Check the preview again because overlays may become visible.

## Inside the project

| Area | What you’ll find |
| --- | --- |
| [Windows client](src) | Rust and Win32 interface, scenes, mixer, recording and streaming |
| [Nava Engine](engine) | Rust frame pacing and motion analysis, a C graphics bridge and the libobs 33.0.3 patch |
| [Verification](verification) | Synthetic game, test scripts and benchmark data |
| [Third-party software](licenses) | Upstream credits and source manifest |

The [complete source package](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0) includes dependency sources and build inputs. The runtime bundles capture modules, FFmpeg and codecs. The Windows capture plugin can update shared files in `%ProgramData%\obs-studio-hook`.

<details>
<summary><strong>Test coverage and bug reports</strong></summary>

A 30-minute test recorded a static 1080p30 scene while streaming to a local RTMP receiver. Shorter tests used a moving synthetic game. Public streaming services and wider game and GPU compatibility still need testing. See the [test report](REPORT.md) for measurements and limitations.

When [reporting a problem](https://github.com/No-SkillDev/Nava-Studio/issues), include your Windows version, GPU, driver, capture source, output settings and steps to reproduce. Remove personal details and stream keys.

</details>

---

Nava Studio is independent of the [OBS Project](https://github.com/obsproject/obs-studio). Nava Studio and the modified libobs are distributed under [GPL-2.0-or-later](LICENSE). Third-party components retain their respective licenses.

