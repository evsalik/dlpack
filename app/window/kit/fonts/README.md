# Fonts of the window

Archivo, cut from the app's variable font (`app/shell/ui/fonts/archivo.woff2`) into one file for each weight and
width the window uses, by `mkfonts.py` here. Each file is a family of its own: `Archivo 400`, `Archivo 500`,
`Archivo 600`, `Archivo 650`, `Archivo 650 Figures` (width 78 %, the big figure).

Archivo has no Cyrillic letters. The four word weights also hold those of Golos Text, drawn at 98 % so that
capitals are as high as Archivo's. They come from `ofl/golostext/GolosText[wght].ttf` of
https://github.com/google/fonts (sha256 `7beaf350d662e9304e61f0781d90ff340ed013c04b2e56607a160db444be2a4c`),
given to `mkfonts.py` as its third argument. Golos Text is Copyright 2019 The Golos Text Project Authors, under
the SIL Open Font License 1.1 too, and names no Reserved Font Name; neither does Archivo.

Why files and not the variable font: on Windows the toolkit does not take a weight between the named ones
(650) or a width from a variable font.

No family name may hold a word for a width or a weight ("Narrow", "Condensed", "Bold"): DirectWrite takes it
out of the name, the family is then not found, and the text comes out in a font of Windows.

Archivo is Copyright 2020 The Archivo Project Authors (https://github.com/Omnibus-Type/Archivo), under the SIL
Open Font License 1.1. Its text is `OFL.txt` here, as the Archivo project publishes it. The files here are
changed versions in the licence's sense (cut and renamed as said above) and stay under the same licence.
