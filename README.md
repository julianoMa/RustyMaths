# RustyMaths

Portage en Rust de MathLM, application NumWorks qui dérive, intègre, résout et
calcule des limites avec un petit transformer embarqué. Elle dresse aussi les
tableaux de signe et de variation, par un calcul classique. Le portage part du code C
reconstruit depuis `mathlm.nwa` ; les poids du modèle sont inchangés.

![Le crabe de RustyMaths](assets/icon.png)

## Compiler

Il faut Rust et Node.js (`nwlink` est récupéré par `npx`).

    rustup target add thumbv7em-none-eabihf
    cargo build --release

L'application est `target/thumbv7em-none-eabihf/release/rustymaths`. C'est
directement un fichier `.nwa` : il suffit de le renommer pour le partager.

`discard.ld` retire du fichier le débogage et le bitcode : l'application pèse
moins de 2,5 Mo.

GitHub compile aussi l'application à chaque pull request et à chaque changement de
`main`. Dans l'onglet `Actions`, ouvrez la dernière exécution de `Compiler` et
téléchargez `rustymaths.nwa` en bas de la page (il faut être connecté à GitHub).

Publier une release lance aussi la compilation, et `rustymaths.nwa` est ajouté aux
fichiers de la release.

## Installer sur la calculatrice

Branchez la calculatrice en USB, puis :

    cargo run --release

**Attention : cette commande remplace les applications déjà installées.**

## Utilisation

Tapez f(x), puis EXE, et choisissez une question dans la grille : dérivée,
primitive, équation f(x) = 0, limite, signe ou variations. Les flèches gauche et
droite déplacent le curseur dans l'expression. Retour revient en arrière, et une
touche de saisie reprend l'expression depuis n'importe quel résultat.

## Tableaux de signe et de variation

Les flèches gauche et droite choisissent une colonne : ses valeurs exactes et
arrondies s'affichent en dessous. EXE passe du tableau à la courbe et inversement.
Var règle l'intervalle, vide au départ : `0,5`, `-π,π` ou `1,∞` (touche Var pour `∞`).

- `≈` annonce une valeur arrondie, `?` une limite que l'application n'a pas
  trouvée, une double barre un point où la fonction n'est pas définie (ou pas
  dérivable, sur la ligne de f').
- Avec sin, cos ou tan (en radians), l'étude se fait sur [0 ; 2π] si
  l'intervalle est vide.
- `log` est le logarithme décimal, et `1/2x` se lit `1/(2x)`, comme sur la
  calculatrice.
- Les zéros des polynômes (jusqu'au degré 12) sont tous trouvés. Pour les autres
  fonctions, la recherche se fait par balayage : deux zéros très proches peuvent
  lui échapper.

## Tester sur ordinateur

Le moteur ne dépend pas de la calculatrice. Indiquez la cible de votre machine
(`rustc -vV`, ligne `host`) :

    cargo test --release --target x86_64-unknown-linux-gnu

## Organisation

- `src/model.rs` : le transformer (poids int4/int3, cache KV en int4)
- `src/tokenizer.rs`, `src/query.rs` : tokens, prompt et décodage
- `src/math.rs` : exp, sin, cos, puissance et demi-précision
- `src/study.rs` : tableaux de signe et de variation, zéros et limites
- `src/expr.rs` : lecture, dérivation et évaluation des expressions
- `src/num.rs`, `src/label.rs` : nombres avec marge d'erreur, écriture exacte
- `src/memory.rs` : mémoire partagée entre le modèle et les tableaux
- `src/pretty.rs`, `src/input.rs` : écriture mathématique, champ de saisie
- `src/app.rs` : clavier et enchaînement des écrans
- `src/table_view.rs`, `src/curve_view.rs`, `src/ui.rs` : dessin
- `src/eadk.rs` : appels système de la calculatrice
- `assets/icon.png` : icône en pixel art, 55 x 56

## Différences avec le C

- Le nom, le titre et l'icône.
- Les tableaux de signe et de variation, la courbe et toute l'interface.
- Un fichier de poids tronqué est refusé, alors que le C ne vérifiait que la
  signature.
- Un token hors vocabulaire (`_`, impossible à saisir) est refusé au lieu de lire
  hors des poids.

Le modèle se trompe parfois : il donne `exp(x)+x*exp(x)` pour la dérivée de
`exp(x^2)`. Ces erreurs viennent des poids, donc de l'original.
