# ADR 0003 : Historique et réglages : formats et emplacements

- **Statut** : accepté
- **Date** : 2026-10-18
- **Décideurs** : propriétaire du dépôt (AresGn)

## Contexte

L'historique (S6, US-040, US-041) garde la trace de chaque action pour la preuve « rien hors règle touché » et l'annulation. Les réglages (US-002 à US-004, US-020, US-035, US-121) gardent langue, thème, mode simple ou avancé, seuils, liste d'exclusion et liste blanche. Aucune donnée ne sort de la machine (US-071). Décisions du 2026-10-18 : historique conservé 12 mois ; l'utilisateur n'efface que les entrées qui ne sont plus annulables.

## Options

Historique : **JSON Lines**, SQLite, un fichier JSON unique. Réglages : **TOML**, JSON.

## Décision

- **Historique en JSON Lines** : un fichier texte, une entrée JSON par ligne, ajoutée en fin de fichier. Champs : `v` (version du schéma), `ts` (UTC, RFC 3339), `action` (`clean`, `restore`, `purge_trash`), `rule_id`, `path`, `size_bytes`, `destination` (`trash` ou `permanent`), `trash_ref` (pour restaurer), `outcome` (`pending`, `ok`, `skipped`, `error`, `uncertain`). Une entrée `pending` est écrite avant l'action, puis son résultat est inscrit ; au démarrage suivant un arrêt brutal, une entrée restée `pending` est vérifiée (design 0001, §3). Lisible dans un éditeur, sans dépendance de base de données.
- **Rotation et effacement** : réécriture complète vers un fichier temporaire puis renommage, pour qu'un arrêt brutal ne tronque jamais le fichier. Suppression des entrées de plus de 12 mois (valeur de départ) et, à la demande, des entrées non annulables (US-040.3, US-040.4).
- **Réglages en TOML**, même langage que les règles. Fichier lu au démarrage, écrit par écriture atomique.
- **Emplacements** : dossiers utilisateur de l'OS, jamais le dossier d'installation. Linux : `$XDG_CONFIG_HOME/breathly/` (réglages) et `$XDG_STATE_HOME/breathly/` (historique) ; Windows : `%APPDATA%\Breathly\` (réglages) et `%LOCALAPPDATA%\Breathly\` (historique). Ces chemins sont fournis par le port `StandardPaths` de `breathly-platform` (ticket #33). **Vérifié le 2026-11-05** dans le code source de `dirs` 7.0.0 : `XDG_STATE_HOME`, s'il est absolu, sinon `~/.local/state` ; `XDG_CONFIG_HOME`, s'il est absolu, sinon `~/.config` ; une valeur vide ou relative est ignorée, comme la spécification XDG le demande. **Vérifié le 2026-11-19** dans `dirs-sys` 0.5.0 : sous Linux, les dossiers de l'utilisateur (`Documents`, `Bureau`, etc.) viennent de `$XDG_CONFIG_HOME/user-dirs.dirs` (sinon `~/.config/user-dirs.dirs`), et sont absents si le fichier ne les déclare pas ; un test relance l'adapter réel avec ces variables redirigées vers un dossier temporaire. Sous Windows, `dirs::state_dir` renvoie `None` : Breathly compose lui-même `%APPDATA%\Breathly` et `%LOCALAPPDATA%\Breathly` à partir des variables, sans les deviner si elles manquent. **Vérifié le 2026-11-19** sur une machine Windows : `SystemStandardPaths` renvoie config/état sous `%APPDATA%\Breathly` et `%LOCALAPPDATA%\Breathly`, le dossier temporaire sous `%TEMP%`, et les dossiers connus (`Documents`, `Images`, `Vidéos`, `Musique`, `Bureau`) via `dirs` (Known Folders) ; aucun chemin n'est inventé si la variable ou le dossier connu manque.

## Conséquences

- Un seul écrivain à la fois sur l'historique (verrou de fichier) ; l'interface et le service Breathly passent par `breathly-disk`, qui est le seul à écrire.
- Un schéma versionné (`v`) permet de lire d'anciennes entrées après une mise à jour.
- Si le volume d'entrées devient un problème, passer à SQLite sera un nouvel ADR ; le format JSON Lines peut s'importer.
- Les chemins sont stockés en clair mais restent sur la machine (US-040.2, US-071).

## Notes datées

### 2026-12-07 — ticket #89

Le vidage écrit `history.jsonl` dans le dossier d'état (`StandardPaths::state_dir`). Chaque ligne `pending` porte un champ `id` (hexadécimal aléatoire, propre à la ligne) en plus des champs de la décision, pour réécrire exactement cette ligne en `ok` ou `error` après l'action. Si l'écriture `pending` échoue, rien n'est purgé. Le chemin reste dans le fichier local et n'est pas renvoyé à l'interface. La rotation à 12 mois et la relecture au démarrage restent hors de ce ticket.

### 2026-12-22 — ticket #81

- Le nettoyage écrit dans le même fichier, au même format que le vidage : une ligne `pending` par élément, réécrite avec son résultat. `path` est le chemin d'origine, jamais celui de la quarantaine (ADR 0018). `trash_ref` reçoit la référence de corbeille avec le résultat `ok`.
- `destination` et `size_bytes` valent `null` pour un élément refusé avant d'être mesuré ou qui n'a aucune destination.
- `partial` (nouvelle valeur de `outcome`) : une suppression définitive interrompue par une erreur. `size_bytes` reçoit alors les octets réellement supprimés, à la place de la taille mesurée. `error` garantit que l'élément est resté entier.
- `uncertain` : l'élément n'est plus à sa place et Breathly ne sait pas le restaurer (envoi non confirmé par la corbeille, ou élément resté dans la quarantaine).
- Le **verrou de fichier** de la décision porte sur un fichier voisin, `history.jsonl.lock`, car l'historique est remplacé par renommage. Chaque écriture le prend : le nettoyage, le vidage et une seconde fenêtre ne s'écrasent pas.
- Limites connues : le fichier est borné à 1 Mo et rien ne le raccourcit avant la rotation (ticket #78) ; au-delà, le nettoyage s'arrête sans rien supprimer. Un chemin qui n'est pas de l'Unicode valide est inscrit de façon approchée. Les lignes d'événement et la relecture restent au ticket #77.
