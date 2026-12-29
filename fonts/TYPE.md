# Nava UI type system

These are renamed OFL derivatives. The original copyright notices and licenses are in the three family-specific OFL files. No system font installation is required.

| Family | Basis | Weights | Coverage |
|---|---|---|---|
| Nava Sans | Manrope | 475 and 705 | Latin and Cyrillic UI |
| Nava Farsi | Vazirmatn | 455 and 675 | Persian and Arabic UI |
| Nava Han | Noto Sans SC | 445 and 650 | Simplified Chinese UI subset |

We use static instances, Windows regular and bold style mapping and tabular digit advances for time and data. Unlisted glyphs in user content may require Windows fallback fonts. Editing languages should include a rebuild of Nava Han. The icon font is provided by Windows. The desktop fonts are separate from the video caption engine.

To regenerate with Python and fontTools 4.69.1, extract type-inputs from the matching source archive and run the following command from the application source directory.

    python fonts/build_faces.py ../type-inputs

inputs.txt contains the SHA-256 digests and download locations of the original font files. Keep the OFL notices with any redistribution.
