"""Fait tourner l'application sans calculatrice, sur un Cortex-M7 émulé (Unicorn).

    npx nwlink@1.0.0 nwa-bin -ts 0x10000000 rustymaths.nwa app.bin
    python outils/emuler.py app.bin

Tape des calculs, vérifie que l'application répond, garde l'historique et se ferme avec
Retour, et mesure la pile utilisée au pire moment. `--ecrans` affiche les textes écrits et
`--vitesse` compte les instructions d'une réponse de l'IA et d'un tableau.
"""
import hashlib
import multiprocessing
import struct
import sys
import unicodedata
import zlib

from unicorn import (
    UC_ARCH_ARM,
    UC_HOOK_BLOCK,
    UC_HOOK_CODE,
    UC_HOOK_INTR,
    UC_MODE_MCLASS,
    UC_MODE_THUMB,
    Uc,
)
from unicorn.arm_const import (
    UC_ARM_REG_C1_C0_2,
    UC_ARM_REG_FPEXC,
    UC_ARM_REG_LR,
    UC_ARM_REG_PC,
    UC_ARM_REG_R0,
    UC_ARM_REG_R1,
    UC_ARM_REG_R2,
    UC_ARM_REG_R3,
    UC_ARM_REG_SP,
    UC_CPU_ARM_CORTEX_M7,
)

FLASH, RAM, STACK, SYSTEM = 0x90000000, 0x20000000, 0x30000000, 0x10000000
# La calculatrice laisse environ 100 Ko à une application : 96 ici, par prudence.
RAM_SIZE, STACK_SIZE = 0x18000, 0x40000
# Fonction du système appelée par un pointeur, et retour de l'application.
DRAW_STRING, END = SYSTEM + 0x100, SYSTEM + 0x200
UNUSED = b"\xa5"
WIDTH, HEIGHT = 320, 240
# Le système d'une N0120, réduit à ce que `eadk::saved_data` lit pour trouver la zone des
# scripts Python : l'emplacement B, l'en-tête de la mémoire vive et la zone elle-même.
SLOT_B, SYSTEM_RAM, SCRIPTS, SCRIPTS_SIZE = 0x90420000, 0x24000000, 0x24010000, 43008
PUSH_RECT, VBLANK, SCAN, RANDOM, SLEEP = 0x14, 0x15, 0x22, 0x2D, 0x31

# `!` est EXE, `o` OK, `T` la boîte à outils, `H` shift, `=` Retour, `#` Retour pendant un
# calcul, `~` et la touche qui suit pendant un calcul d'avance (`&` : plus tard dans ce
# calcul), `p` la puissance, `P` pi, `V` Var ; `e l s c t r` écrivent exp( ln( sin( cos( tan(
# sqrt(. Une espace laisse passer deux tours de boucle sans appuyer.
KEYS = dict(zip("i<^v>oTH=#!xVelpsctPr", [21, 0, 1, 2, 3, 4, 16, 12, 5, 5, 52, 14, 15, 18, 19, 23, 24, 25, 26, 27, 28]))
KEYS |= dict(zip("789()456*/123+-0.,", [30, 31, 32, 33, 34, 36, 37, 38, 39, 40, 42, 43, 44, 45, 46, 48, 49, 22]))

# Chaque calcul part d'une application neuve et la quitte avec Retour.
SESSIONS = [
    # Dérivées.
    "xp3-3x+1!1====",
    "xp9+xp8+xp7+xp6+xp5+xp4+xp3+xp2+x+1!1====",
    "((((((x+1)*x+2)*x+3)*x+4)*x+5)*x+6)*x!1====",
    "xpx*exp2+1)*lx)/(1+sx)p2)!1====",
    "x+*2!1===",
    # Primitive, équation, limite.
    "3xp4-2x+1!8====",
    "xp2-5x+6!4====",
    "sx)/x!70!====",
    # Les mêmes, plus longues à calculer, puis une primitive confiée à l'IA.
    "xp2*exp2x)*s3x)!8====",
    "tx)-1!4====",
    "xp3-x-1!4====",
    "lx)/(xp2+1)!8====",
    # Une primitive qui ne s'écrit pas avec les fonctions usuelles.
    "xtx)!8====",
    "e-xp2)*cx)!8====",
    "lx)/(x+1)!8====",
    # Sa valeur approchée entre deux bornes, corrigées, puis hors du domaine de f.
    "xtx)!8!0,1!====",
    "xtx)!8!0,V!======",
    "xtx)!8!0,2!V=====",
    "rxp3+1)!8!2,0!====",
    # Étapes de calcul, jusqu'en bas : une par une, puis toutes avec OK ou un réglage.
    "xp2*exp3x)!1!vvvvvvvv^=====",
    "xp3-6xp2+11x-6!4!!!vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv=====",
    "xp3-6xp2+11x-6!4!!!ovvvvvvvvvvvvvv^!!=====",
    "xp2*sx)!8!ovvvvvvvvvv=====",
    "Tvv>=xp2*sx)!8!vvvvvvvvvv!!Tvv<=v!=====",
    "lxp2-3x+1)!4!vvvvvvvvvvvvvv=====",
    "(xp2-4)/(x-2)!72!!vvv=====",
    "((x+1)*exp2x)*sx))/(1+xp2)!1!ovvvvvvvvvvvvvvvv=====",
    # Tableaux et courbes.
    "xp2-5x+6!6>>!>!V0,5!====",
    "xp3-3x+1!3>>!<!====",
    "xp3-3x+1!6!>>>>><<<<<=====",
    "1/(xp2-1)!3!>>>><<<<=====",
    "sx)!6V0,9P!>>!<<<>>>>>>=====",
    "tx)+1/(x-1)!3>>!<!====",
    "xp9-xp7+3xp5-x+1!3>>!=====",
    # Inéquations, avec le tableau et la courbe.
    "xp2-5x+6!5!v!!>======",
    "(x+1)/(x-2)!5v4-x/2!vv!>!======",
    "(sx)+cx))*e-x)!5vv1/2!vvvv!!======",
    # Tangentes, avec la courbe, le zoom et le retour au cadrage de départ.
    "xp3-3x+1!22!v!>>>+v======",
    "sx)*e-x)!2P/4!vvvv!<<<o>o--======",
    "r(xp2+1)/x)!21!!=V-2!!===",
    "rx)!20!!=====",
    # Étude complète, jusqu'en bas, avec le tableau, la courbe et un intervalle.
    "(xp2+1)/(x-4)!9vvvvvvvvvvvvvvvvvvvv!>!======",
    "xp2*exp2x)*s3x)!9vvvvvvvvV0,3!v!!======",
    # Suites : selon n, puis récurrences avec un premier terme et un seuil.
    "v0vxp2-5x+1v100!vvvvvvvvvvvvvv^====",
    "v05-3*0.8px!vvvvvvvv====",
    "v0v(-0.5)px/(x+1)!vvvvvvvvvv====",
    "v0>vrx+2)v0v1.99!vvvvvvvvvvvvvv====",
    "v0>vcx)v1!vvvvvvvvvv====",
    # Un terme qui n'existe pas, puis des fautes dans la formule et dans le premier terme.
    "v0>vlx)v2!vvv====",
    "v0vx+*2!1!====",
    "v0>x/2+1/xv5!vvvvvvvv!v,!!=2!====",
    # Un seuil que rien ne franchit : calcul stoppé, puis recommencé.
    "v0vsx)v5!#!====",
    # Nombres complexes.
    "(1+2i)(3-i)!vvvvvvvv^====",
    "((1+r3)i)/(1-i))p5+e2iP/3)!vvvvvvvvvvvvvvvvvvvv====",
    "i/(i-i)!<x!!===",
    "xp2+x+1!4!vvvvvvvv=====",
    # Fautes de saisie, corrigées aussitôt.
    "x+*2!1T>=3!!====",
    "xp2-1!6V3,1!!T>=====",
    # Raccourcis de la grille.
    "xp2-5x+6!0=!1=8=3=21!=7====",
    # Les flèches dans la grille, puis les chapitres sans fonction.
    "xp2-5x+6!>>vv^<<v!=<v>^vvv>^^^^v!====",
    "v>^v!2+i!===!==",
    # Aide des touches, par-dessus l'accueil, un tableau et une courbe.
    "HTTHxxp2-5x+6!6HvH=!HoH!>=====",
    # Paramètres, par-dessus l'accueil, la saisie, un tableau et une courbe.
    "T>v>>>>>>^<!!v!!=xp2-5x+6T!=!6Tv!T>!T^>TH=>=====",
    # Calculs arrêtés : par l'IA, sans elle, un tableau et une inéquation, puis recommencés.
    "lx)/(xp2+1)!8#8====",
    "tx)-1!4#4====",
    "e-xp2)!8!0,99!#!====",
    "tx)+1/(x-1)!3#6#5!#!====",
    # Fractions modifiées au milieu, et une expression qui défile.
    "1/(1/(1/x+1)+2)<<<<<<<<<<<x>>>>>>!1====",
    "x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x+x<<<<<<<<<<!1====",
    # Zoom, curseur libre, thème sombre et historique.
    "xp3-3x+1!3!++>>o>>>^v--<<<======",
    "T>=tx)!6!-o>>>>T<=-<<<======",
    "xp2/(xp2+1)!1===((1/2)px+r(x/(x+1)))/(1/x)!!===^v!==",
]

# Une primitive par l'IA, une autre et deux équations sans elle, une intégrale, un tableau et
# sa courbe, la même avec 8 flèches, puis avec deux zooms. Enfin, la saisie seule.
SPEEDS = ["lx)/(xp2+1)!8====", "xp2*sx)!8====", "tx)-1!4====", "xp3-x-1!4====", "xtx)!8!0,1!====", "sx)+x!3!=====", "sx)+x!3!>>>><<<<=====", "sx)+x!3!++======", "xp3-3x+1=="]


class Calculator:
    def __init__(self, data, keys, scripts=None, random=0):
        self.random = random
        self.keys, self.all_texts = list(keys), []
        self.scans, self.texts, self.log = 0, [], hashlib.sha256()
        # L'écran au lancement, puis après chaque touche.
        self.screens = []
        # Entre deux attentes, l'application regarde le clavier pendant un calcul.
        self.waited = True
        # Deux octets par pixel ; `pixels` compte ceux qui ont été écrits.
        self.screen, self.pixels = bytearray(2 * WIDTH * HEIGHT), 0
        self.uc = uc = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
        uc.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M7)
        uc.mem_map(FLASH, 0x800000)
        uc.mem_write(FLASH, data)
        for start, size in (RAM, RAM_SIZE), (STACK, STACK_SIZE), (SYSTEM, 0x1000):
            uc.mem_map(start, size)
        uc.mem_write(STACK, UNUSED * STACK_SIZE)
        uc.mem_write(SYSTEM, struct.pack("<I", DRAW_STRING | 1))
        uc.mem_write(DRAW_STRING, b"\x70\x47")  # bx lr
        uc.hook_add(UC_HOOK_INTR, self.system_call)
        uc.hook_add(UC_HOOK_CODE, self.draw_string, begin=DRAW_STRING, end=DRAW_STRING)
        if scripts is not None:
            uc.mem_map(SYSTEM_RAM, 0x40000)
            uc.mem_write(SLOT_B, struct.pack("<I8sII", 0xDEC0EDFE, b"23.2.5", SCRIPTS, SCRIPTS_SIZE))
            uc.mem_write(SYSTEM_RAM, struct.pack("<4I", 0xEFEEDBBA, 0, SLOT_B, 0xEFEEDBBA))
            magic = struct.pack("<I", 0xEE0BDDBA)
            uc.mem_write(SCRIPTS, magic + scripts.ljust(SCRIPTS_SIZE, b"\0") + magic)
        self.entry = FLASH + struct.unpack_from("<I", data, 20)[0]

    def run(self):
        """Lance l'application et renvoie la pile utilisée, en octets."""
        # Met en marche l'unité de calcul flottant.
        self.uc.reg_write(UC_ARM_REG_C1_C0_2, 0xF00000)
        self.uc.reg_write(UC_ARM_REG_FPEXC, 0x40000000)
        self.uc.reg_write(UC_ARM_REG_SP, STACK + STACK_SIZE)
        self.uc.reg_write(UC_ARM_REG_LR, END | 1)
        self.uc.emu_start(self.entry | 1, END)
        if self.uc.reg_read(UC_ARM_REG_PC) != END:
            raise RuntimeError("L'application s'est arrêtée au mauvais endroit.")
        if self.keys:
            raise RuntimeError(f"Fermée trop tôt : il restait {''.join(self.keys)}")
        stack = self.uc.mem_read(STACK, STACK_SIZE)
        return len(stack) - next(i for i, b in enumerate(stack) if b != UNUSED[0])

    def count_instructions(self):
        """Compte les passages dans chaque bloc ; `instructions` fait le total."""
        self.blocks = blocks = {}

        def block(uc, address, size, _):
            key = address, size
            blocks[key] = blocks.get(key, 0) + 1

        self.uc.hook_add(UC_HOOK_BLOCK, block)

    def instructions(self):
        total = 0
        for (address, size), passes in self.blocks.items():
            at, count = 0, 0
            while at < size:
                high = self.uc.mem_read(address + at + 1, 1)[0] >> 3
                at += 4 if high >= 0b11101 else 2
                count += 1
            total += count * passes
        return total

    def fill(self, x, y, width, height, color):
        self.pixels += width * height
        for row in range(y, min(y + height, HEIGHT)):
            at = 2 * (WIDTH * row + x)
            self.screen[at : at + 2 * width] = struct.pack("<H", color & 0xFFFF) * width

    def draw_string(self, uc, *_):
        address, point, large, front, sp = map(
            uc.reg_read,
            (UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_SP),
        )
        text = bytes(uc.mem_read(address, 140)).split(b"\0")[0].decode()
        back = int.from_bytes(uc.mem_read(sp, 2), "little")
        self.texts.append(text)
        self.all_texts.append(text)
        # Sans la police : chaque caractère est un rectangle d'une couleur à lui.
        x, y, (width, height) = point & 0xFFFF, point >> 16, (10, 18) if large & 1 else (7, 14)
        for char in text:
            if not unicodedata.combining(char):
                look = f"{char} {front & 0xFFFF} {back}".encode()
                self.fill(x, y, width, height, zlib.crc32(look))
                x += width

    def system_call(self, uc, number, _):
        call = uc.mem_read(uc.reg_read(UC_ARM_REG_PC) - 2, 1)[0]
        if call == PUSH_RECT:
            a, b, color = map(uc.reg_read, (UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2))
            self.fill(a & 0xFFFF, a >> 16, b & 0xFFFF, b >> 16, color)
        elif call == SCAN:
            self.scan()
        elif call == RANDOM:
            self.uc.reg_write(UC_ARM_REG_R0, self.random)
        elif call == SLEEP:
            self.waited = True
        elif call != VBLANK:
            raise RuntimeError(f"Exception {number}, appel {call:#x}, à {uc.reg_read(UC_ARM_REG_PC):#x}")

    def scan(self):
        if not self.waited:
            self.polls += 1
            if self.keys[:1] in (["~"], ["&"]):
                if self.keys[0] == "&" and self.polls < 100:
                    self.press(0)
                    return
                # Relâchée ensuite, avant la touche suivante.
                self.press(1 << KEYS[self.keys[1]])
                del self.keys[:2]
                self.scans += 1
                return
            stop = self.keys[:1] == ["#"]
            if stop:
                self.keys.pop(0)
            self.press(stop << KEYS["#"])
            return
        self.waited, self.polls = False, 0
        if "--ecrans" in sys.argv and self.texts:
            print(" ".join(t for t in self.texts if t), flush=True)
        self.texts = []
        # Seul compte ce qu'on voit, pas la façon de le dessiner.
        if self.scans % 2 == 0:
            self.log.update(self.screen)
            self.screens.append(hashlib.sha256(self.screen).digest())
        # Une touche, puis aucune, pour que chaque appui compte.
        self.scans += 1
        pressed = 0
        if self.scans % 2 == 0:
            if not self.keys:
                raise RuntimeError("L'application ne s'est pas fermée avec Retour.")
            key = self.keys.pop(0)
            if key in "#~&":
                raise RuntimeError("Le calcul a fini avant d'être arrêté.")
            pressed = 0 if key == " " else 1 << KEYS[key]
        self.press(pressed)

    def press(self, pressed):
        self.uc.reg_write(UC_ARM_REG_R0, pressed & 0xFFFFFFFF)
        self.uc.reg_write(UC_ARM_REG_R1, pressed >> 32)


def play(keys):
    with open(sys.argv[1], "rb") as file:
        calculator = Calculator(file.read(), keys)
    if "--vitesse" in sys.argv:
        calculator.count_instructions()
        calculator.run()
        return calculator.instructions(), calculator.pixels
    return calculator.run(), calculator.log.hexdigest()


def check_save():
    """Les réglages et l'historique reviennent, et les scripts Python restent intacts."""
    with open(sys.argv[1], "rb") as file:
        data = file.read()
    content = b"essai.py\0\1print(1)\0"
    script = struct.pack("<H", 2 + len(content)) + content
    first = Calculator(data, "T>v>>v>=x+1!!====", script)
    first.run()
    kept = bytes(first.uc.mem_read(SCRIPTS + 4, SCRIPTS_SIZE))
    # Les paramètres, l'historique, sa première fonction, puis sa dérivée : sans
    # l'historique, fermée trop tôt.
    second = Calculator(data, "T=^!!!====", kept)
    second.run()
    after = bytes(second.uc.mem_read(SCRIPTS + 4, SCRIPTS_SIZE))
    # Seule l'astuce de l'écran de lancement a changé, à côté du bit du thème.
    name = b"rustymaths.sav\0"
    changed = [i for i, (a, b) in enumerate(zip(kept, after)) if a != b]
    if not (kept.startswith(script) and changed == [kept.find(name) + len(name) + 2]):
        raise RuntimeError("La zone des scripts Python a été abîmée.")
    if not {"sombre", "violet", "toutes"} <= set(second.all_texts):
        raise RuntimeError("Le thème sombre ou la couleur n'a pas été gardé.")
    # Un fichier d'avant les couleurs : leurs bits, à côté du nombre de fonctions, sont nuls.
    old = bytearray(kept)
    old[kept.find(name) + len(name) + 3] &= 7
    third = Calculator(data, "T=^!!!====", bytes(old))
    third.run()
    if not {"sombre", "orange", "une par une"} <= set(third.all_texts):
        raise RuntimeError("Un ancien fichier n'est plus lu.")
    print("Réglages et historique gardés après la fermeture, ancien fichier compris")


def check_loading():
    """L'écran de lancement laisse place à l'accueil, sans toucher à rien."""
    with open(sys.argv[1], "rb") as file:
        data = file.read()
    calculator = Calculator(data, " " * 50 + "=")
    calculator.run()
    # « rad » n'est écrit que sur l'accueil.
    if "rad" not in calculator.all_texts:
        raise RuntimeError("L'écran de lancement ne se ferme pas tout seul.")
    print("L'écran de lancement se ferme tout seul")


# Un calcul, de quoi le demander, de quoi le redemander, et le nombre de calculs attendu.
REOPENED = [
    ("lx)/(xp2+1)!", "8", "=8", 1),
    ("tx)-1!", "4", "=!", 1),
    ("xp3-3x+1!", "1", "=^+1!1", 2),
    ("xp3-3x+1!", "1", "=^!1", 1),
    ("xp3-3x+1!", "3", "!!v=!", 1),
    ("sx)/x!7", "0!", "=7!", 1),
    ("sx)/x!7", "0!", "=7+1!", 2),
    ("xp2-5x+6!5", "!", "!!===5!", 1),
    ("xp2-5x+6!5", "!", "=5v!", 2),
    ("xp2-5x+6!5", "!", "=51!", 2),
    ("xp2!2", "1!", "!!=2!", 1),
    ("xp2-1!", "6", "V0,5!", 2),
    ("xp2+1!", "1", "=8=1", 3),
]


def check_reopen(case):
    """Le dernier résultat se rouvre sans calcul, et seulement s'il répond à la question."""
    start, ask, again, expected = case
    with open(sys.argv[1], "rb") as file:
        calculator = Calculator(file.read(), start + ask + again + "====")
    calculator.run()
    computed = calculator.all_texts.count("Calcul en cours...")
    if computed != expected:
        raise RuntimeError(f"{computed} calculs au lieu de {expected} : {start}{ask}{again}")
    first, second = len(start + ask), len(start + ask + again)
    if expected == 1 and calculator.screens[first] != calculator.screens[second]:
        raise RuntimeError(f"Le résultat rouvert est différent : {start}{ask}{again}")


# De quoi laisser l'application calculer d'avance (deux espaces) ou l'interrompre, les mêmes
# touches sans attendre, et le nombre de fois où l'on voit « Calcul en cours... ».
PREPARED = [
    ("sx)+x!>>  !====", "sx)+x!3====", 0),
    # Celle qui a fait redémarrer une calculatrice.
    ("(2x+1)*e-x)!  !====", "(2x+1)*e-x)!1====", 0),
    ("xp3-3x+1!  !!v!  =====", "xp3-3x+1!1!v!=====", 0),
    ("tx)-1!v  4====", "tx)-1!4====", 0),
    ("lx)/(xp2+1)!vv>  !====", "lx)/(xp2+1)!8====", 0),
    ("(xp2+1)/(x-4)!vv>>  !====", "(xp2+1)/(x-4)!9====", 0),
    ("xtx)!vv>  !!0,1!====", "xtx)!8!0,1!====", 1),
    # Une faute n'apparaît qu'en ouvrant la question.
    ("x+*2!  !===", "x+*2!1===", 0),
    # La touche qui interrompt agit, puis la suivante, même identique.
    ("lx)/(xp2+1)!vv>  ~^^===", "lx)/(xp2+1)!vv>^^===", 0),
    ("lx)/(xp2+1)!vv>  &^^===", "lx)/(xp2+1)!vv>^^===", 0),
    ("lx)/(xp2+1)!vv>  &!====", "lx)/(xp2+1)!8====", 1),
    ("lx)/(xp2+1)!vv>  &=x==", "lx)/(xp2+1)!vv>=x==", 0),
    ("lx)/(xp2+1)!vv>  &T>====", "lx)/(xp2+1)!vv>T>====", 0),
    # Un calcul d'avance, fini ou interrompu, efface le dernier résultat : il est refait.
    ("tx)-1!4=^  4====", "tx)-1!4====", 2),
    ("lx)/(xp2+1)!6=v<  &^6!=====", "lx)/(xp2+1)!6!=====", 2),
    ("lx)/(xp2+1)!8=^>  8====", "lx)/(xp2+1)!8====", 2),
    ("xtx)!8=^>  !=8!0,1!====", "xtx)!8!0,1!====", 3),
    # Un résultat calculé d'avance pour une autre fonction ne sert pas.
    ("xp2-1!  =+1!1====", "xp2-1+1!1====", 1),
]


def check_prepared(case):
    """Le calcul d'avance donne le même écran, sans gêner aucune touche."""
    keys, plain, expected = case
    with open(sys.argv[1], "rb") as file:
        data = file.read()
    first, second = Calculator(data, keys), Calculator(data, plain)
    first.run()
    second.run()
    computed = first.all_texts.count("Calcul en cours...")
    if computed != expected:
        raise RuntimeError(f"{computed} calculs visibles au lieu de {expected} : {keys}")
    # L'écran d'avant les derniers appuis sur Retour.
    end = len(plain) - len(plain.rstrip("="))
    if first.screens[-end] != second.screens[-end]:
        raise RuntimeError(f"Un calcul d'avance a changé l'écran : {keys}")


def attempt(job):
    """Le résultat d'un essai et son erreur : un échec n'empêche pas de voir les autres."""
    check, case = job
    try:
        return check(case), None
    except Exception as error:
        return None, f"{case} : {error}"


def run_all(pool, check, cases):
    """Le résultat de chaque essai ; s'arrête après le dernier si l'un a échoué."""
    results = pool.map(attempt, [(check, case) for case in cases], chunksize=1)
    errors = [error for _, error in results if error]
    if errors:
        sys.exit("\n".join(errors))
    return [result for result, _ in results]


if __name__ == "__main__":
    if "--vitesse" in sys.argv:
        for keys in SPEEDS:
            instructions, pixels = play(keys)
            print(f"{instructions / 1e6:.1f} M instructions, {pixels / 1e6:.2f} M pixels : {keys}")
        sys.exit()
    check_loading()
    check_save()
    with multiprocessing.Pool() as pool:
        run_all(pool, check_reopen, REOPENED)
        print("Dernier résultat rouvert sans le recalculer")
        run_all(pool, check_prepared, PREPARED)
        print("Calcul d'avance interrompu par toutes les touches, sans rien perdre")
        results = run_all(pool, play, SESSIONS)
    for keys, (stack, log) in zip(SESSIONS, results):
        print(f"{stack:6} octets de pile, écrans {log[:12]} : {keys}")
    print(f"Pile maximale : {max(stack for stack, _ in results)} octets")
