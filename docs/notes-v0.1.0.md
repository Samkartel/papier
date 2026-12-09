Première version publique. Le fichier à télécharger est `Papier-v0.1.0.exe` : il se lance directement, sans installation et sans droits administrateur.

**Ce qu'elle fait**

- fusionner plusieurs PDF, dans l'ordre de la liste
- extraire des pages (`1-3, 7, 9-`)
- supprimer des pages
- sept langues : français (par défaut), allemand, anglais, espagnol, italien, portugais, néerlandais
- réglages : ouverture automatique du résultat, conservation de la liste, dossier de sortie, taille de l'interface
- glisser-déposer, `Ctrl+O`, compteurs de pages, jamais d'écrasement muet

**Vérifications**

- 11 tests automatisés (6 unitaires, 5 d'intégration sur de vrais PDF) : tous verts
- aucune connexion réseau ouverte par l'application
- Windows 10/11 64 bits, exécutable non signé (SmartScreen : « Informations complémentaires » puis « Exécuter quand même »)

**SHA-256** : `5de7c9af602a2712861641b54c7bcd030890e1c38c4878090196ae016fddff18`
