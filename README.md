# BHAAAA launcher

Lanceur portable, en français, destiné à l'exécution d'un titre Xbox Series sur PC Windows.
L'application tient dans un fichier unique, `BHAAAA.exe`, à placer dans le dossier du jeu.

> **Aucun fichier de jeu n'est distribué dans ce dépôt.** L'utilisateur doit disposer de sa propre copie.

## Fonctionnalités

- Détection automatique du fichier du jeu dans le dossier courant, ou sélection manuelle.
- Installation du moteur de rendu, au choix :
  - téléchargement de la version publiée par ses auteurs, avec **vérification de l'empreinte SHA-256** avant installation ;
  - compilation depuis les sources.
- Récupération des runtimes officiels : Direct3D 12 (Microsoft), DLSS et Streamline (NVIDIA) ou FSR, SDL3.
- Précompilation des shaders avant la première partie, afin de limiter les ralentissements.
- Configuration du profil console (Series S ou X), de la mise à l'échelle, de la génération d'images et des contrôles.
- Mise à jour automatique du lanceur à partir des versions publiées dans ce dépôt.

## Installation

1. Télécharger `BHAAAA.exe` depuis la page **Releases**.
2. Placer le fichier dans le dossier du jeu.
3. L'exécuter. Le moteur et les runtimes sont téléchargés automatiquement au premier démarrage.
   L'application n'étant pas signée, Windows affiche un avertissement SmartScreen :
   sélectionner **Informations complémentaires**, puis **Exécuter quand même**.
4. Suivre les étapes affichées sur la page d'accueil, puis lancer le jeu.

Les fichiers produits par le lanceur sont regroupés dans un sous-dossier `BHAAAA/` adjacent à l'exécutable.

## Prérequis

- Windows 10 ou 11, 64 bits.
- Carte graphique compatible Direct3D 12.
- Environ 10 Go d'espace disque disponible, davantage en mode compilation.

## Compilation du lanceur (développement)

Cette section ne concerne pas l'utilisation courante : le lanceur publié dans les Releases est prêt à l'emploi et installe le moteur automatiquement au premier démarrage.

Prérequis : Node.js et Rust.

```
npm install
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
```

Le script de compilation neutralise les chemins de compilation dans le binaire produit
et affiche l'empreinte SHA-256 du résultat.

## Confidentialité

Le lanceur ne transmet aucune donnée. Les connexions réseau se limitent au téléchargement
du moteur de rendu, de ses mises à jour et des runtimes, depuis leurs sources officielles
(GitHub, NVIDIA, Microsoft).

## Licence

GPL-3.0. Le moteur de rendu employé est un projet tiers, distribué sous sa propre licence.
