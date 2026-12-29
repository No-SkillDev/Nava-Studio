# Nava Studio

**Record a screen, window or game and stream it live on Windows x64.** Nava combines a native Rust desktop app with Nava Engine 3.1, built on a modified libobs 33.0.3. No separate OBS installation is required.

[**Download 0.7.0 · Pre-release**](https://github.com/No-SkillDev/Nava-Studio/releases/tag/v0.7.0) · [Build guide](BUILD.md) · [Test results](REPORT.md) · [License](LICENSE)

## Get started

| Download | How to use it |
| --- | --- |
| [Windows installer](https://github.com/No-SkillDev/Nava-Studio/releases/download/v0.7.0/Nava-0.7-Setup.exe) | Close any running copies, install, then open **Nava Studio 0.7** from Start. Older desktop shortcuts may still point to 0.6. |
| [Portable ZIP](https://github.com/No-SkillDev/Nava-Studio/releases/download/v0.7.0/Nava-0.7.zip) | Extract the entire archive into a new folder. Start `Nava.exe` there. |
| [Complete source package](https://github.com/No-SkillDev/Nava-Studio/releases/download/v0.7.0/Nava-0.7-Sources.zip) | Use this archive to rebuild the release. It includes the engine changes, dependency sources and build scripts. |
| [SHA-256 checksums](https://github.com/No-SkillDev/Nava-Studio/releases/download/v0.7.0/Nava-0.7-SHA256.txt) | Compare the file you downloaded with the corresponding line using `Get-FileHash` in PowerShell. |

This is an **unsigned testing build** for 64-bit Windows 10 (build 19041 or newer) and Windows 11. Back up `%LOCALAPPDATA%\NavaStudio07\settings.json` before upgrading from 0.7 RC1. Portable and installed copies share these preferences.

1. Pick a display, window or game. Make sure the preview shows only what you want to share.
2. Check your audio and output folder. Desktop audio starts enabled and the microphone starts muted.
3. Use **Record** for a short local test. Play it back before streaming.
4. To stream, choose **Go live**, provide the server URL and stream key separately, then check the destination and confirm. Prefer RTMPS. Keep the key private.

## What's in 0.7

- Record and stream together with a shared encoder when both outputs use the same settings. Independent recording quality can require a second encoder.
- Encode H.264 with NVIDIA NVENC or x264. Preview refresh is capped at 60 fps independently of output frame rate.
- Recover from some Game Capture stalls by switching to the matching game window. In-window overlays may become visible. Check the preview after a switch.
- Use the interface in English, Persian, Arabic, German, French, Spanish, Russian or Simplified Chinese.

## Test coverage

A 30-minute local recording and RTMP test used a static internal scene at 1080p30. Separate short synthetic game tests covered moving content. These checks do not establish compatibility with every commercial game, GPU or public streaming service. See [the validation report](REPORT.md) for hardware details, frame timing and limitations.

Please [report reproducible issues](https://github.com/No-SkillDev/Nava-Studio/issues) with the Windows build, GPU, driver, selected source, output settings and steps to reproduce. Remove stream keys and personal information.

## راهنمای نصب فارسی

برای نصب، فایل **Nava-0.7-Setup.exe** را بگیرید. برنامه را از منوی Start با نام **Nava Studio 0.7** باز کنید. میان‌بر قدیمی ممکن است نسخهٔ قبلی را اجرا کند. برای استفادهٔ بدون نصب، تمام فایل‌های **Nava-0.7.zip** را در یک پوشهٔ تازه استخراج و **Nava.exe** را اجرا کنید.

این نسخه آزمایشی و بدون امضای دیجیتال است. قبل از پخش زنده یک ضبط کوتاه بگیرید و تصویر و صدا را بررسی کنید. صدای سیستم به‌طور پیش‌فرض فعال و میکروفن خاموش است. کلید پخش را در گزارش خطا قرار ندهید.

## Attribution

Nava Studio is an independent project and is not affiliated with the OBS Project. The application and modified libobs are distributed under GPL-2.0-or-later. See [LICENSE](LICENSE) and the third-party notices in the distribution. The bundled Windows capture plugin can update shared capture components under `%ProgramData%\obs-studio-hook`.
