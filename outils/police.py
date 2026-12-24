"""Dessine la police de la version PC, proche de celle de la calculatrice.

    pip install pillow
    python outils/police.py SourceCodePro-Regular.ttf pc/police.bin

Pour chaque caractère : son code (4 octets), puis un octet d'opacité par pixel en
grand (10 x 18) et en petit (7 x 14). `src/pc.rs` lit ce fichier.
"""
import struct
import sys

from PIL import Image, ImageDraw, ImageFont

CHARACTERS = "".join(map(chr, range(0x20, 0x7F))) + "°±²·×÷çêîôûœΔπ→∞∫√≈≠≤≥\u0300\u0301"
# Largeur, hauteur, ligne de base et taille de la police.
LARGE, SMALL = (10, 18, 14, 10 / 0.6), (7, 14, 11, 7 / 0.6)


def draw(char, width, height, baseline, size):
    font = ImageFont.truetype(sys.argv[1], size, layout_engine=ImageFont.Layout.BASIC)
    image = Image.new("L", (width, height))
    ImageDraw.Draw(image).text((0, baseline), char, fill=255, font=font, anchor="ls")
    return image.tobytes()


with open(sys.argv[2], "wb") as file:
    for char in CHARACTERS:
        file.write(struct.pack("<I", ord(char)) + draw(char, *LARGE) + draw(char, *SMALL))
