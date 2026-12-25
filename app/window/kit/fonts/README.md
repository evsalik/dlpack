# Fonts of the window

Archivo, cut from the app's variable font (`app/shell/ui/fonts/archivo.woff2`) into one file for each weight and
width the window uses, by `mkfonts.py` here. Each file is a family of its own: `Archivo 400`, `Archivo 500`,
`Archivo 600`, `Archivo 650`, `Archivo 650 Figures` (width 78 %, the big figure).

Why files and not the variable font: on Windows the toolkit does not take a weight between the named ones
(650) or a width from a variable font.

No family name may hold a word for a width or a weight ("Narrow", "Condensed", "Bold"): DirectWrite takes it
out of the name, the family is then not found, and the text comes out in a font of Windows.

Archivo is Copyright 2020 The Archivo Project Authors (https://github.com/Omnibus-Type/Archivo), under the SIL
Open Font License 1.1. Its text is `OFL.txt` here, as the Archivo project publishes it. The files here are
changed versions in the licence's sense (cut and renamed as said above) and stay under the same licence.
