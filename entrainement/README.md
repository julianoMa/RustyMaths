# Réentraîner le modèle

L'entraînement repart des poids de l'application et les améliore avec des exercices
générés au hasard. Par défaut, le fichier de poids garde exactement la même taille : ni
l'architecture ni le nombre de bits ne changent.

## Sur Windows, avec une carte NVIDIA

Double-cliquez sur `entrainer.bat`. La première fois, il installe PyTorch dans le
dossier `venv`, puis prépare les exercices. L'entraînement dure ensuite 6 heures par défaut.

- `Ctrl+C` arrête et enregistre. Relancer le fichier reprend au même endroit.
- `entrainer.bat --heures 10` change la durée.
- `entrainer.bat --lot 256 --vitesse 0.0005` utilise moins de mémoire graphique. Les
  réglages par défaut en demandent environ 5 Go.
- `entrainer.bat --couches 5 --heures 3` entraîne un modèle plus petit, à partir des
  couches les plus utiles du modèle actuel. Chaque couche retirée allège l'application
  de 0,28 Mo. Le résultat est dans `resultats/5-couches`.
- Pour recommencer à zéro, supprimez `resultats/reprise.pt`.

## Résultat

Le meilleur modèle est `resultats/weights.bin`. À la fin, le programme compare l'ancien
et le nouveau sur le grand test. Il ne touche jamais à `assets/weights.bin`.
Pour utiliser un modèle plus petit dans l'application, il faut aussi changer `N_LAYERS`
dans `ia/src/model.rs`.

    python noter.py resultats/weights.bin --erreurs

Les poids d'origine réussissaient 86 des 600 questions. Ceux de l'application, obtenus
en 2 heures sur une RTX 3060 Ti, en réussissent 584.

## Fichiers

- `modele.py` : le modèle de `ia/src/model.rs` en PyTorch, avec les mêmes arrondis
- `vocabulaire.py` : tokens et mise en forme des questions
- `maths.py`, `correction.py` : calcul formel, et vérification d'une réponse
- `exercices.py` : générateur ; `python exercices.py` montre des exemples
- `test.txt` : le grand test, jamais montré pendant l'entraînement
- `bases.txt` : calculs à savoir par cœur, appris et comptés à part
