<div align="center">

<img src="assets/icon.png" width="110" alt="Le crabe de RustyMaths">

# RustyMaths

**Une petite IA de maths qui tourne directement sur ta calculatrice NumWorks, sans Internet.**

[![Compilation](https://github.com/julianoMa/RustyMaths/actions/workflows/compiler.yml/badge.svg?branch=stable)](https://github.com/julianoMa/RustyMaths/actions/workflows/compiler.yml?query=branch%3Astable)
![NumWorks N0110, N0115 et N0120](https://img.shields.io/badge/NumWorks-N0110%20%7C%20N0115%20%7C%20N0120-FFB734)
![Écrit en Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Fonctionne hors ligne](https://img.shields.io/badge/hors%20ligne-100%20%25-2EA44F)

[![Télécharger rustymaths.nwa](https://img.shields.io/badge/T%C3%A9l%C3%A9charger-rustymaths.nwa-B7410E?style=for-the-badge)](#1-télécharger-lapplication)

</div>

Tape une fonction, choisis une question, et RustyMaths te donne :

- sa **dérivée**, une **primitive**, les solutions de **f(x) = 0** ou une **limite** ;
- son **tableau de signe** ou son **tableau de variation**, avec les valeurs ;
- sa **courbe**, avec les points importants.

| Choisir une question | Tableau de variation |
| :---: | :---: |
| ![Écran d'accueil avec la grille de questions](docs/accueil.png) | ![Tableau de variation de x³-3x+1](docs/variations.png) |
| **Courbe** | **Tableau de signe** |
| ![Courbe de x³-3x+1](docs/courbe.png) | ![Tableau de signe de x²-5x+6](docs/signe.png) |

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

<details>
<summary>Aucune version sur la page ?</summary>

<br>

Tu peux prendre le fichier compilé automatiquement par GitHub. Il faut être connecté à
un compte GitHub (gratuit).

1. Ouvre la [liste des compilations réussies](https://github.com/julianoMa/RustyMaths/actions/workflows/compiler.yml?query=branch%3Astable+is%3Asuccess).
2. Clique sur la première de la liste.
3. En bas de la page, dans `Artifacts`, clique sur `rustymaths.nwa`.

</details>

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
2. Choisis une question avec les flèches, puis appuie sur `EXE`.
3. Appuie sur `Retour` pour revenir en arrière, et pour quitter quand le champ est vide.

| Touche | Dans un tableau ou sur une courbe |
| --- | --- |
| `←` `→` | Passer d'une valeur à l'autre |
| `EXE` | Passer du tableau à la courbe, et inversement |
| `Var` | Choisir l'intervalle : `0,5`, `-π,π` ou `1,∞` |

<details>
<summary>Lire les tableaux et écrire les fonctions</summary>

<br>

- `≈` annonce une valeur arrondie.
- `?` annonce une limite que l'application n'a pas trouvée.
- Une double barre marque un point où la fonction n'est pas définie, ou pas dérivable
  sur la ligne de f'.
- Les angles sont en radians. Avec sin, cos ou tan, l'étude se fait sur [0 ; 2π] si tu
  ne choisis pas d'intervalle.
- `log` est le logarithme décimal, et `1/2x` se lit `1/(2x)`.
- Pendant la saisie d'un intervalle ou d'une limite, la touche `Var` écrit `∞`.

</details>

## Peut-on se fier aux réponses ?

- **La dérivée** est calculée sans l'IA : elle est exacte.
- **Primitive, équation et limite** viennent de l'IA, qui **se trompe parfois** : par
  exemple, sa primitive de `cos(x)^2` est fausse. L'application refait donc le calcul
  autrement et affiche sous la réponse :

  | Message | Ce que ça veut dire |
  | --- | --- |
  | Réponse vérifiée par le calcul | Tu peux t'y fier. |
  | Réponse fausse, ne t'y fie pas | L'IA s'est trompée. |
  | Incomplet : il manque une solution | Les solutions données sont justes, mais il y en a d'autres. |
  | Non vérifiée : l'IA peut se tromper | L'application n'a pas pu conclure : vérifie toi-même. |

  La vérification compare des valeurs approchées : c'est très fiable, mais ce n'est pas une
  démonstration.
- **Les tableaux et la courbe** sont calculés sans l'IA. Ils sont plus fiables, mais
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
