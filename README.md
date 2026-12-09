# Papier

**Fusionner, extraire et supprimer des pages d'un PDF — sur ton ordinateur, gratuitement, sans compte.**

Papier est une petite application de bureau Windows qui fait trois choses et les fait bien.
Aucun fichier ne quitte la machine, aucun serveur, aucune inscription, aucune limite de taille,
aucun filigrane. Un seul `.exe` : tu le lances, tu déposes tes PDF, tu cliques.

![Écran principal de Papier](docs/apercu-fusion.png)

## Télécharger et installer

1. Va dans **[Releases](../../releases/latest)** et télécharge `Papier-v0.1.0.exe`.
2. Mets le fichier où tu veux — Bureau, clé USB, n'importe où.
3. Double-clique dessus. C'est tout : **aucune installation, aucun droit administrateur**,
   aucune DLL à côté, rien dans le registre.

Au premier lancement, Windows peut afficher un avertissement SmartScreen (« Windows a protégé
votre PC ») : l'exécutable n'est pas signé par un certificat payant. Clique sur
**Informations complémentaires → Exécuter quand même**. Le code est public, tu peux le lire ici
et le recompiler toi-même (voir plus bas).

Pour désinstaller : supprime l'exécutable et, si tu veux effacer les préférences,
le dossier `%APPDATA%\Papier`.

## Ce qu'il fait

| Fonction | Détail |
|---|---|
| **Fusionner** | plusieurs PDF en un seul, dans l'ordre de la liste (flèches pour réordonner) |
| **Extraire des pages** | garde seulement `1-3, 7, 9-` et écrit un nouveau fichier |
| **Supprimer des pages** | retire les pages demandées, garde tout le reste |

Et les détails qui évitent de chercher :

- glisser-déposer plusieurs fichiers, ou `Ctrl+O`, ou le bouton **Parcourir**
- nombre de pages et taille de chaque fichier, total en tête de liste
- bouton **Ouvrir le PDF** à la fin, pour voir le résultat tout de suite
- bouton **Vider la liste**, réordonnancement par flèches, retrait d'un fichier
- un PDF passé en argument (double-clic, glisser sur l'icône) s'ouvre directement
- jamais d'écrasement muet : un fichier déjà présent devient `nom (2).pdf`

## Réglages

![Écran des réglages](docs/apercu-reglages.png)

- **Langue** : français, allemand, anglais, espagnol, italien, portugais, néerlandais.
- **Ouvrir le PDF à la fin**, **garder la liste après une opération**.
- **Dossier de sortie** : demander à chaque fois, à côté du PDF d'origine, ou un dossier fixe.
- **Taille de l'interface** : 90 %, 100 %, 115 %, 130 %.
- **Réinitialiser les réglages** en un clic.

Tout est enregistré dans `%APPDATA%\Papier\reglages.txt` — six lignes lisibles, rien d'autre.

## Vie privée

- Pas de télémétrie, pas de mise à jour silencieuse, pas de compte.
- **Aucune connexion réseau** n'est ouverte par l'application : les PDF sont traités en mémoire,
  page par page, par le code Rust embarqué.
- Le seul fichier écrit en dehors de tes PDF est le fichier de réglages cité plus haut.

## Ce qu'il ne fait pas (encore)

- images (JPG/PNG) → PDF, compression réelle des images intégrées
- rotation de pages, numérotation, filigrane texte
- aperçu miniature des pages avant extraction

Ces trois pistes sont la feuille de route ; rien n'est annoncé avant d'être fait.

## Construire

Prérequis : [Rust](https://rustup.rs) 1.85 ou plus récent et, sous Windows, un linker
(Visual Studio Build Tools avec la charge « C++ », ou MinGW-w64).

```bash
cargo build --release
# -> target/release/papier.exe
```

Avec MinGW, sans Visual Studio :

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Les tests couvrent les trois opérations sur de vrais fichiers PDF, construits à la volée :

```bash
cargo test
```

## Comment c'est fait

Rust pur, aucune dépendance à un service : [`eframe`/`egui`](https://github.com/emilk/egui)
pour l'interface native, [`lopdf`](https://github.com/j-f-liu/lopdf) pour la structure PDF,
[`rfd`](https://github.com/PolyMeilex/rfd) pour les boîtes de dialogue système.
La police [Archivo](https://github.com/Omnibus-Type/Archivo) (licence OFL) est embarquée dans
l'exécutable. Rien d'autre : pas de framework web, pas de runtime à installer.

## Licence

MIT — utilise-le, modifie-le, redistribue-le, vends-le si tu veux.
Le code reste libre : c'est le but.
