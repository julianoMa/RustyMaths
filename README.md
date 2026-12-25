<div align="center">

<img src="assets/icon.png" width="110" alt="Le crabe de RustyMaths">

# RustyMaths

**Une petite IA de maths qui tourne directement sur ta calculatrice NumWorks, sans Internet.**

[![Compilation](https://github.com/julianoMa/RustyMaths/actions/workflows/compiler.yml/badge.svg?event=release)](https://github.com/julianoMa/RustyMaths/actions/workflows/compiler.yml?query=event%3Arelease)
![NumWorks N0110, N0115 et N0120](https://img.shields.io/badge/NumWorks-N0110%20%7C%20N0115%20%7C%20N0120-FFB734)
![Écrit en Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Fonctionne hors ligne](https://img.shields.io/badge/hors%20ligne-100%20%25-2EA44F)

[![Télécharger rustymaths.nwa](https://img.shields.io/badge/T%C3%A9l%C3%A9charger-rustymaths.nwa-B7410E?style=for-the-badge)](#1-télécharger-lapplication)

**[Essaie-la dans ton navigateur](https://julianoma.github.io/RustyMaths/)**, sur ordinateur ou sur téléphone.

</div>

Tape une fonction, choisis une question, et RustyMaths te donne :

- sa **dérivée**, une **primitive**, les solutions de **f(x) = 0** ou une **limite** ;
- les solutions d'une **inéquation**, comme `x²-4 ≥ x`, sous forme d'intervalles ;
- l'équation d'une **tangente**, tracée sur la courbe ;
- l'étude d'une **suite** : premiers termes, sens de variation, limite et seuil ;
- le détail d'un calcul avec des **nombres complexes**, et toutes leurs écritures ;
- son **tableau de signe** ou son **tableau de variation**, avec les valeurs ;
- son **étude complète**, comme au bac : ensemble de définition, limites, dérivée, signe de
  la dérivée et variations ;
- sa **courbe**, avec les points importants : tu peux zoomer et t'y déplacer ;
- les **étapes du calcul**, avec les règles utilisées.

Les fractions et les racines sont écrites comme sur papier. Tu peux aussi retrouver tes
dernières fonctions dans l'**historique**, passer au **thème sombre** et choisir ta **couleur**.

| Choisir une question | Dérivée |
| :---: | :---: |
| ![Écran d'accueil avec la grille de questions](docs/accueil.png) | ![Dérivée de x²/(x²+1), écrite comme sur papier](docs/fraction.png) |
| **Étapes du calcul** | **Tableau de variation** |
| ![Étapes de la dérivée de x²·sin(x), avec la règle du produit](docs/etapes.png) | ![Tableau de variation de x³-3x+1](docs/variations.png) |
| **Tableau de signe** | **Courbe** |
| ![Tableau de signe de x²-x-1, avec ses zéros exacts](docs/signe.png) | ![Courbe de x³-3x+1, agrandie, avec le curseur libre](docs/courbe.png) |
| **Historique** | **Thème sombre** |
| ![Historique des dernières fonctions](docs/historique.png) | ![Courbe de x/(x²+1) en thème sombre](docs/sombre.png) |

## Installation

### Ce qu'il te faut

- Une calculatrice NumWorks **N0110, N0115 ou N0120**. Le modèle est écrit dans
  `Paramètres` > `À propos`. La N0100 n'est pas compatible.
- Un ordinateur avec **Google Chrome** ou **Microsoft Edge**. Firefox, Safari et les
  téléphones ne peuvent pas installer d'application sur la calculatrice.
- Un câble USB qui transmet les données, comme celui fourni avec la calculatrice.

### 1. Télécharger l'application

Ouvre la [page des versions](https://github.com/julianoMa/RustyMaths/releases) et
télécharge `rustymaths.nwa` dans la version la plus récente.

### 2. L'envoyer sur la calculatrice

1. Branche la calculatrice à l'ordinateur et allume-la.
2. Avec Chrome ou Edge, ouvre **[my.numworks.com/apps](https://my.numworks.com/apps)**,
   le site officiel de NumWorks.
3. Connecte la calculatrice depuis la page, puis choisis-la dans la fenêtre du navigateur.
4. Ajoute le fichier `rustymaths.nwa`.
5. Lance l'installation et attends la fin avant de débrancher.

> [!IMPORTANT]
> L'installation **remplace les applications déjà ajoutées**. Pour les garder,
> sélectionne aussi leurs fichiers `.nwa` à l'étape 4.

### 3. L'ouvrir

RustyMaths apparaît à la fin du menu principal, avec son crabe orange. C'est prêt !

## Utilisation

1. Tape ta fonction, par exemple `x^3-3x+1`, puis appuie sur `EXE`.
2. Choisis une question avec les flèches, puis appuie sur `EXE`. Elles sont rangées par
   chapitres. Plus rapide : tape son numéro, de `0` à `9`.
3. Appuie sur `Retour` pour revenir en arrière.

**Écrire une fraction ou une puissance.** Tape `/` ou `^` : la formule se dessine comme sur
papier, et une petite case montre ce qui manque. Mets des parenthèses quand il y a plusieurs
termes, comme `(x+1)/(x-1)` ou `x^(1/2)`. Pour sortir de la fraction, tape `+`, `-` ou `*`.

**Corriger une faute.** Si la formule est mal écrite, une flèche montre l'endroit à corriger.
Le curseur y est déjà : tape la suite ou efface.

**Voir les étapes.** Sous une dérivée, une primitive, une équation ou une limite, appuie
encore sur `EXE`. Les étapes se découvrent une par une, pour te laisser chercher : `EXE` montre
la suivante et `OK` les montre toutes. Les flèches `↑` et `↓` font défiler l'écran. Si tu
préfères tout voir d'un coup, change `Étapes` dans les paramètres. Si `EXE : étapes` ne
s'affiche pas en bas de l'écran, l'application n'a pas de méthode claire à montrer.

**Calculer une intégrale.** Quand l'application ne trouve pas de primitive, appuie sur `EXE` et
tape deux bornes, comme `0,1` : elle donne une valeur approchée de l'intégrale. Il faut que la
fonction soit définie partout entre les deux.

**Résoudre une inéquation.** Choisis `Inéquation`, puis `<`, `≤`, `>` ou `≥` avec `↑` et `↓`.
Tape le second membre, avec ou sans `x`, ou laisse vide pour comparer à 0. `EXE` donne les
solutions, puis le tableau de signe qui les justifie.

**Faire l'étude complète.** Choisis `Étude` : tout s'affiche à la suite, de l'ensemble de
définition aux extremums. `↑` et `↓` font défiler, `EXE` ouvre le tableau de variation, puis la
courbe, et `Var` choisit l'intervalle.

**Trouver une tangente.** Choisis `Tangente` et tape l'abscisse du point, comme `2` ou `π/4`.
L'équation s'affiche avec le calcul, puis `EXE` trace la tangente en vert sur la courbe.

**Étudier une suite.** Choisis `Suites`, même sans fonction, puis `Selon n` ou `Récurrence`
avec `←` et `→`. Descends avec `↓` et tape la formule : la touche `x,n,t` écrit `n`, ou `u(n)`
pour une récurrence comme `u(n+1) = 0,5u(n)+3`, qui demande aussi `u(0)`. Avec un seuil,
l'application cherche à partir de quel rang la suite le franchit. Quand rien ne prouve le sens
de variation ou la limite, elle le dit et ne donne qu'une conjecture.

**Calculer avec des nombres complexes.** Sur l'écran d'accueil, appuie sur la touche `i`, ou
choisis `Complexes` avec `↓`, même sans fonction, puis tape ton calcul, comme `(1+2i)(3-i)` ou `2exp(iπ/3)`. `EXE` donne les étapes, le conjugué, le
module, l'argument et les formes algébrique, trigonométrique et exponentielle. Les équations
du second degré donnent aussi leurs solutions complexes quand le discriminant est négatif.

**Reprendre une fonction.** Sur le champ `f(x)`, la flèche `↑` ouvre l'historique des sept
dernières fonctions étudiées.

**Revoir le dernier résultat.** Redemande la même question sur la même fonction : la réponse
revient aussitôt, sauf si l'application a commencé à en calculer une autre d'avance.

**Aller plus vite.** Pendant que tu choisis une question, l'application calcule déjà celle qui
est encadrée : la réponse s'ouvre souvent aussitôt. N'importe quelle touche interrompt ce calcul
et agit tout de suite. La version en ligne, déjà rapide, ne le fait pas.

**Arrêter un calcul.** Si `Calcul en cours...` dure trop longtemps, appuie sur `Retour` : tu
reviens à ta question, sans rien perdre.

**Retrouver une touche.** La touche `shift` affiche l'aide de toutes les touches, sur un seul
écran. Appuie sur n'importe quelle touche pour revenir où tu étais.

**Changer le thème ou la couleur.** La touche boîte à outils ouvre les paramètres, sur tous
les écrans. Choisis un réglage avec `↑` et `↓`, change-le avec `←` et `→`, puis reviens où tu
étais avec `Retour`. Il y a cinq couleurs, chacune en clair et en sombre.

**Quitter.** Sur le champ `f(x)`, appuie sur `Retour` pour l'effacer, puis encore sur
`Retour` pour sortir aussitôt. C'est plus rapide que la touche `Home`, et c'est la façon
recommandée. L'historique et les paramètres sont gardés.

**Où sont-ils gardés ?** Dans un petit fichier `rustymaths.sav`, à côté de tes scripts Python :
il prend moins de 500 octets, et l'application ne touche pas à tes scripts. Il disparaît avec
eux quand la calculatrice est réinitialisée. S'il n'y a plus de place, rien n'est gardé.

| Touche | Dans un tableau ou sur une courbe |
| --- | --- |
| `←` `→` | Passer d'une valeur à l'autre |
| `EXE` | Passer du tableau à la courbe, et inversement |
| `Var` | Choisir l'intervalle : `0,5`, `-π,π` ou `1,∞` |

| Touche | Seulement sur une courbe |
| --- | --- |
| `+` `-` | Zoomer et dézoomer autour du point |
| `OK` | Passer au curseur libre, puis revenir aux points du tableau |
| `←` `→` | Déplacer le curseur libre, de plus en plus vite si on reste appuyé |
| `↑` `↓` | Déplacer la vue vers le haut ou vers le bas |
| `Retour` | Retrouver la vue de départ |

<details>
<summary>Lire les tableaux et écrire les fonctions</summary>

<br>

- `≈` annonce une valeur arrondie.
- Les nombres s'affichent avec une virgule, comme en cours, mais se tapent avec la touche `.` :
  la touche `,` sépare les bornes d'un intervalle. `0,5` va donc de 0 à 5.
- Sur la courbe, la partie grise est hors de l'intervalle étudié. Les nombres sont écrits le
  long des axes, ou au bord de l'écran quand un axe n'est pas visible.
- `?` annonce une limite que l'application n'a pas trouvée.
- Une double barre marque un point où la fonction n'est pas définie, ou pas dérivable
  sur la ligne de f'.
- Les angles sont en radians. Avec sin, cos ou tan, l'étude se fait sur [0 ; 2π] si tu
  ne choisis pas d'intervalle. C'est toujours le cas pour une inéquation.
- `log` est le logarithme décimal, et `1/2x` se lit `1/(2x)`.
- Pendant la saisie d'un intervalle ou d'une limite, la touche `Var` écrit `∞`.

</details>

## Peut-on se fier aux réponses ?

- **Dérivée, primitive, équation et limite** sont calculées sans l'IA quand l'application
  sait le faire, ce qui est le cas des questions courantes. Sinon, l'IA répond. Elle a
  réussi 585 des 600 questions de notre test, mais elle **se trompe parfois** : l'application
  vérifie donc sa réponse. Un message sous le résultat dit ce qu'il en est :

  | Message | Ce que ça veut dire |
  | --- | --- |
  | Calculée et vérifiée, sans l'IA | Tu peux t'y fier. |
  | Valeurs arrondies, sans l'IA | Tu peux t'y fier, mais il n'y a pas de forme exacte. |
  | Réponse vérifiée par le calcul | L'IA a répondu juste : tu peux t'y fier. |
  | Incomplet : il manque une solution | Les solutions données sont justes, mais il y en a d'autres. |
  | Non vérifiée : l'IA peut se tromper | L'application n'a pas pu conclure : vérifie toi-même. |

  Quand le calcul montre que la réponse de l'IA est fausse, l'application ne l'affiche pas :
  elle écrit seulement qu'elle n'a pas trouvé.
- **Certaines primitives ne s'écrivent pas** avec les fonctions du lycée : c'est démontré pour
  `x*tan(x)`, `exp(x^2)` ou `sin(x)/x`. L'application le dit pour les formes les plus connues,
  sans demander à l'IA.
- **La valeur approchée d'une intégrale** est calculée sans l'IA. Si ses chiffres ne sont pas
  sûrs, ou si la fonction n'est pas définie sur tout l'intervalle, l'application n'en donne pas.

  Ces calculs s'appuient sur des valeurs approchées : c'est très fiable, mais ce n'est pas une
  démonstration.
- **Les étapes** viennent toujours du calcul, jamais de l'IA.
- **Les tableaux, la courbe et les inéquations** sont calculés sans l'IA. Ils sont plus fiables, mais
  deux zéros très proches peuvent échapper à la recherche quand la fonction n'est pas
  un polynôme.

## En cas de problème

**La calculatrice n'est pas détectée.** Vérifie que tu utilises Chrome ou Edge, ferme les
autres onglets ouverts sur le site de NumWorks et essaie un autre câble USB.

**L'application a disparu.** Le mode examen et certaines réinitialisations masquent ou
suppriment les applications ajoutées. Il suffit de la réinstaller.

**Autre chose ?** [Ouvre une issue](https://github.com/julianoMa/RustyMaths/issues/new) en
indiquant le modèle de ta calculatrice et sa version, écrits dans `Paramètres` > `À propos`.

## Pour les développeurs

Compilation, tests et organisation du code sont expliqués dans
[docs/DEVELOPPEMENT.md](docs/DEVELOPPEMENT.md).

RustyMaths est un portage en Rust de MathLM. C'est un projet indépendant, sans lien avec
l'entreprise NumWorks.
