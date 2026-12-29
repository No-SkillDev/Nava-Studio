<div align="center">

# Nava Studio

**Screen recording and live streaming for Windows**

Capture a game, a window or a display. Record locally, go live, or do both with one encoder.

[**Get Nava Studio 0.7.0 →**](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0)　·　[Build from source](BUILD.md)　·　[Test results](REPORT.md)　·　[Report a bug](https://github.com/No-SkillDev/Nava-Studio/issues)

</div>

---

| Platform | Release | Desktop app | Media engine | License |
| --- | --- | --- | --- | --- |
| Windows 10/11 x64 | [0.7.0 · Pre-release](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0) | Rust + Win32 | Nava Engine 3.1 | [GPL-2.0-or-later](LICENSE) |

## Start your first recording

1. **Open Nava Studio 0.7** from the Windows Start menu. No separate OBS installation is required.
2. **Choose a source.** Select the display, window or game you want to share. Check the preview for private content.
3. **Check audio.** Desktop audio starts enabled. The microphone starts muted.
4. **Select Record.** Save a short clip and play it back before a longer session.

To stream, choose **Go live** and enter your server URL and stream key separately. Prefer RTMPS. Keep the key private.

## What you can do

| Feature | How it works |
| --- | --- |
| **Record while streaming** | Share one H.264 encoder when both outputs use the same settings. Choose separate encoding for independent recording quality. |
| **Capture games** | If Game Capture stalls, Nava can switch to the matching game window. Check the preview again because overlays may become visible. |
| **Choose an encoder** | Use NVIDIA NVENC for hardware encoding or x264 on the CPU. |
| **Set the output frame rate** | The preview refreshes at up to 60 fps. Recording and streaming can run at higher frame rates. |

> [!NOTE]
> Version 0.7.0 is an unsigned pre-release. The [release page](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0) has the installer, portable build, complete source package and checksums.

## Inside Nava

The native Windows client is written in Rust. Nava Engine 3.1 combines Rust frame pacing and motion analysis with a C graphics bridge and a modified build of libobs 33.0.3. The distribution includes capture modules, FFmpeg and codecs.

| Directory | Contents |
| --- | --- |
| [src](src) | Desktop interface, scene management, audio, recording and streaming |
| [engine](engine) | Rust timing and motion code, graphics bridge, libobs patch and build tools |
| [verification](verification) | Synthetic game, test scripts and benchmark data |
| [licenses](licenses) | Upstream attribution and source manifest |

## Testing and feedback

The 30-minute test recorded and streamed a static 1080p30 scene to a local RTMP receiver. Shorter tests used a moving synthetic game. Results vary by hardware and workload. Public streaming services and wider game compatibility still need testing.

[Open an issue](https://github.com/No-SkillDev/Nava-Studio/issues) with your Windows version, GPU, driver, capture source, output settings and steps to reproduce. Remove personal details and stream keys first.

## License and credits

Nava Studio is an independent project built on [OBS Studio](https://github.com/obsproject/obs-studio). It is not affiliated with the OBS Project. The Windows capture plugin can update shared capture components in `%ProgramData%\obs-studio-hook`.

Nava Studio and the modified libobs are available under [GPL-2.0-or-later](LICENSE). Third-party components retain their respective licenses. The complete source package and third-party notices are included in the release assets.

