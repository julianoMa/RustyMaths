# Développer RustyMaths

RustyMaths est un portage en Rust de MathLM, réalisé à partir du code C reconstruit
depuis `mathlm.nwa`. Le modèle a ensuite été réentraîné. Pour simplement installer
l'application, suivez le [README](../README.md).

## Compiler

Il faut Rust et Node.js (`nwlink` est récupéré par `npx`).

    rustup target add thumbv7em-none-eabihf
    cargo build --release

L'application est `target/thumbv7em-none-eabihf/release/rustymaths`. C'est
directement un fichier `.nwa` : il suffit de le renommer pour le partager.

Deux réglages gardent l'application légère :

- tout est compilé pour la taille, sauf le modèle (le paquet `ia`), compilé pour la
  vitesse ;
- `sections.ld` regroupe les fonctions, ce qui évite d'écrire le nom et l'index de
  chacune dans le fichier, et retire ce que la calculatrice n'utilise pas.

Publier une release sur GitHub lance les tests et la compilation, puis ajoute
`rustymaths.nwa` aux fichiers de la release. C'est le seul build automatique.

Pour compiler sans publier, ouvrez `Compiler` dans l'onglet `Actions`, cliquez sur
`Run workflow` et choisissez la branche. `rustymaths.nwa` se télécharge ensuite en bas
de la page de l'exécution (il faut être connecté à GitHub).

## Installer sur la calculatrice

Branchez la calculatrice en USB, puis :

    cargo run --release

**Attention : cette commande remplace les applications déjà installées.**

## Tester sur ordinateur

`rustymaths-pc.html` est l'application elle-même, dans une page web : ouvrez le fichier
dans un navigateur, puis tapez au clavier ou cliquez sur les touches. Il se télécharge en bas de la page de
l'exécution, comme `rustymaths.nwa`. La vitesse et la mémoire ne sont pas celles de la
calculatrice, et `Retour` n'y arrête pas un calcul, qui dure bien moins d'une seconde. Pour
la refaire :

    rustup target add wasm32-unknown-unknown
    cargo build --release --target wasm32-unknown-unknown
    python outils/page_pc.py target/wasm32-unknown-unknown/release/rustymaths.wasm rustymaths-pc.html

Le workflow met aussi cette page en ligne, sur <https://julianoma.github.io/RustyMaths/>, à
chaque exécution réussie. Il faut l'avoir permis une fois, dans `Settings` > `Pages` :
choisir `GitHub Actions` comme source.

La calculatrice est redessinée dans `pc/page.html`. Les conditions de NumWorks interdisent
de reprendre et de republier leur simulateur : n'y copiez ni image, ni code, ni logo.

Le moteur ne dépend pas de la calculatrice. Indiquez la cible de votre machine
(`rustc -vV`, ligne `host`) :

    cargo test --workspace --release --target x86_64-unknown-linux-gnu

Le workflow essaie aussi l'application elle-même sur un processeur émulé : il tape des
calculs, vérifie qu'elle se ferme avec Retour, et affiche la pile utilisée, la taille du
fichier et la place prise sur la calculatrice. Pour le refaire avec un `rustymaths.nwa` :

    pip install unicorn
    npx nwlink@1.0.0 nwa-bin -ts 0x10000000 rustymaths.nwa app.bin
    python outils/emuler.py app.bin --ecrans

## Organisation

- `ia/src/model.rs` : le transformer (poids int4/int3, cache KV en int4)
- `src/tokenizer.rs`, `src/query.rs` : tokens, prompt et décodage
- `ia/src/math.rs` : exp, sin, cos, puissance et demi-précision
- `src/study.rs` : tableaux de signe et de variation, zéros et limites
- `src/study/exact.rs` : réponses calculées sans l'IA
- `src/study/steps/` : étapes de calcul, tirées du calcul exact et jamais de l'IA
- `src/study/steps/inequality.rs` : inéquations, d'après le tableau de signe
- `src/study/steps/full.rs` : étude complète, d'après le tableau de variation
- `src/study/steps/sequence.rs` : suites ; ce qui n'est pas établi est présenté comme une
  conjecture
- `src/study/steps/tangent.rs` : tangente en un point
- `src/study/steps/complex.rs` : calculs avec i, formes et racines complexes
- `src/study/integral.rs` : valeur approchée d'une intégrale
- `src/study/mistake.rs` : fautes de saisie, et où elles sont
- `src/study/check.rs` : vérification des réponses de l'IA
- `src/expr.rs` : lecture, dérivation et évaluation des expressions
- `src/expr/integral.rs` : primitives des formes courantes
- `src/expr/impossible.rs` : fonctions sans primitive usuelle, d'après des théorèmes
- `src/expr/formula.rs` : écriture d'une dérivée ou d'une primitive
- `src/num.rs`, `src/label.rs` : nombres avec marge d'erreur, écriture exacte
- `src/memory.rs` : mémoire partagée entre le modèle et les tableaux, et résultat mis de côté
- `src/pretty.rs`, `src/input.rs` : symboles et exposants, champ de saisie
- `src/layout.rs` : fractions et racines dessinées comme sur papier, même pendant la saisie
- `src/history.rs` : dernières fonctions étudiées
- `src/save.rs` : réglages, dernière astuce et historique gardés à côté des scripts Python
- `src/app.rs` : clavier et enchaînement des écrans
- `src/table_view.rs`, `src/curve_view.rs`, `src/steps_view.rs`, `src/ui.rs` : dessin
- `src/settings_view.rs` : écran des paramètres ; les couleurs au choix sont dans `src/ui.rs`
- `src/loading_view.rs` : écran de lancement et ses astuces ; son crabe est recopié de `assets/icon.png`
- `ia/` : le modèle, dans son propre paquet
- `outils/emuler.py` : essai de l'application sans calculatrice
- `outils/exclusifs.py` : refuse les instructions qui peuvent faire redémarrer la calculatrice
- `src/eadk.rs` : appels système de la calculatrice
- `src/pc.rs`, `pc/page.html` : les mêmes appels pour la version PC, et sa page
- `outils/page_pc.py` : réunit la version PC en un seul fichier
- `outils/essai_pc.js` : essai de la version PC dans Chrome
- `outils/police.py` : dessine `pc/police.bin`, tirée de Source Code Pro (licence OFL)
- `assets/icon.png` : icône en pixel art, 55 x 56

## Différences avec le C

- Le nom, le titre et l'icône.
- Les tableaux de signe et de variation, la courbe et toute l'interface.
- Un fichier de poids tronqué est refusé, alors que le C ne vérifiait que la
  signature.
- Un token hors vocabulaire (`_`, impossible à saisir) est refusé au lieu de lire
  hors des poids.
- Les poids : le modèle a été réentraîné et réduit de 7 à 4 couches. Il réussit 585 des
  600 questions du grand test, contre 86 avec les poids d'origine. Voir
  [entrainement](../entrainement/README.md).
- Les réponses sont calculées sans le modèle quand c'est possible. Il ne sert que pour le
  reste, et ses réponses sont vérifiées.

Le modèle se trompe parfois, d'où cette vérification. Elle réutilise la mémoire du
modèle une fois la réponse écrite.

Une question se calcule d'avance quand elle est choisie sur l'accueil (`App::prepare`). Ce
calcul remplace le dernier résultat : il n'y a pas la place de garder les deux.

La calculatrice laisse environ 100 Ko de mémoire vive à une application. Au-delà, le site de
NumWorks ne peut pas l'installer : l'envoi ne démarre pas. Le workflow refuse donc une
application qui en réserve plus de 96 Ko.
