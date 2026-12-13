# Méga Morpion

[English](README.md) · **Français**

Le morpion dans le morpion, pour macOS et Windows : à deux sur le même écran, ou entre deux ordinateurs du même réseau.

<p align="center">
  <img src="assets/screenshots/fr-game-light.png" width="300" alt="Partie en cours, thème clair">
  <img src="assets/screenshots/fr-game-dark.png" width="300" alt="Partie en cours, thème sombre">
</p>

## Règles

- Le plateau compte 9 petites grilles. La case où tu joues envoie l'adversaire dans la petite grille correspondante.
- 3 symboles alignés gagnent une petite grille. 3 petites grilles alignées gagnent la partie.
- Si la grille imposée est gagnée ou pleine, on joue dans n'importe quelle grille ouverte.

## Jouer

- **Partie locale** : les deux joueurs jouent à tour de rôle sur le même écran.
- **En réseau (même Wi-Fi)** : un joueur clique **Créer une partie** et donne le code de 6 caractères. L'autre clique **Rejoindre**, tape le code, **Chercher**, vérifie l'adresse et **Connecter**.

L'interface suit la langue (français ou anglais) et le thème du système. Le bouton en haut à droite bascule entre clair et sombre ; l'app retient ton choix.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/fr-home-dark.png">
    <img src="assets/screenshots/fr-home-light.png" width="250" alt="Écran d'accueil">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/fr-wait-dark.png">
    <img src="assets/screenshots/fr-wait-light.png" width="250" alt="Attente avec le code de la partie">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/fr-join-dark.png">
    <img src="assets/screenshots/fr-join-light.png" width="250" alt="Rejoindre avec le code">
  </picture>
</p>

Au premier lancement, autorise l'app dans le pare-feu (réseau privé). Ports : TCP 47321, UDP 47322. Après 10 codes erronés différents, la partie se ferme d'elle-même : il suffit d'en créer une nouvelle.

## Réfléchir

| Action | Effet |
|---|---|
| Clic droit sur une case | la remplir en bleu |
| Maj / Ctrl ou Cmd / Alt + clic droit | rouge / vert / jaune |
| Même couleur une seconde fois | effacer la case |
| Clic droit hors du plateau, ou Échap | tout effacer |

Les couleurs ne s'affichent que sur ton écran et disparaissent à chaque nouvelle manche.

## Télécharger

Les installeurs sont construits par GitHub Actions (workflows **Windows** et **macOS**, lancés à la main ou par un tag `v*`) : `.msi` et `-setup.exe` pour Windows, `.dmg` universel pour macOS. Ils se téléchargent dans les **Artifacts** du build.

Les apps ne sont pas signées. Sur macOS, autorise l'app une fois dans Réglages Système → Confidentialité et sécurité → **Ouvrir quand même**. Sur Windows, clique **Informations complémentaires** → **Exécuter quand même**.

## Compiler

Prérequis : Rust stable et la CLI Tauri 2 (`cargo install tauri-cli --version "^2"`).

```bash
cargo tauri dev                                  # lancer l'app
cargo test --manifest-path src-tauri/Cargo.toml  # tests
cargo tauri build                                # installeur dans src-tauri/target/release/bundle
```

Fait avec Tauri 2, Rust et du HTML/CSS/JS sans framework.
