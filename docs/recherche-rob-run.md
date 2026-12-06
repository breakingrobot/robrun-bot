# ROB RUN : faits et sources de données

Relevé du 4 décembre 2026. Le jeu change vite : chaque chiffre porte sa provenance. **[Officiel]** = Kefir ou Steam,
**[Fan]** = site communautaire (souvent tiré des fichiers du jeu), **[Incertain]** = non confirmé.

## Le jeu

- ROB RUN, de Kefir, Steam appid **4262460**, gratuit, accès anticipé depuis le 4 novembre 2026, Windows. [Officiel]
- Extraction shooter PvP à Looty Bay : on entre en civil, criminel ou flic (tout le groupe prend le même rôle), on
  braque, on extrait, on revend, on blanchit. [Fan, d'après Kefir]
- Groupe plafonné à 3. Clan : 100 membres, lié à un seul serveur de jeu. Rangs en jeu : Leader, Officer, Fighter,
  Recruit. [Officiel pour les plafonds, Fan pour les rangs]

## Wipe et serveurs de jeu

- Chaque serveur de jeu est effacé 7 jours après son ouverture. Pas de jour fixe. [Officiel]
- Serveurs neufs chaque jour : Europe 17 h UTC, US Est 20 h ET, plus des ouvertures selon la charge. [Officiel]
- Identifiant : région + `-0` + espace + 4 chiffres (`EU-0 1810`), parfois écrit `EU-01810`. Nom en deux mots, non
  unique : toujours partager l'identifiant. [Fan]
- Conservé au wipe : cosmétiques, nom, temps de prison, B-Coins. [Officiel]
- Temps de prison : 1 an par 500 000 $ possédés au wipe, 40 ans au plus par serveur et par jour. [Fan pour le taux,
  Officiel pour les plafonds depuis le 4 décembre]
- Serveurs « Seasoned » : 500 ans de prison ou 17,99 $ d'achats, TPM 2.0 et Secure Boot. Matchmaking séparé. [Officiel]
- Changer de serveur fait perdre argent, équipement, base et appartenance au clan. [Officiel + Fan]

## Sources de données

| Source | Contenu | Conditions |
|---|---|---|
| Steam `ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid=4262460` | Joueurs en ligne | Sans clé |
| Steam `ISteamNews/GetNewsForApp/v2/?appid=4262460&feeds=steam_community_announcements` | Annonces et patch notes, en anglais seulement | Sans clé. Sans le filtre `feeds`, des articles de presse s'y mêlent |
| Steam `ISteamUser/GetPlayerSummaries` | État en ligne et jeu en cours d'un profil public | Clé d'API Steam |
| Steam `IPlayerService/GetOwnedGames/v1/?steamid=…&appids_filter[0]=4262460&include_played_free_games=1` | Temps de jeu du compte sur ROB RUN : `playtime_forever` et `playtime_2weeks` (minutes, ce dernier absent sans partie récente) | Clé d'API Steam, détails de jeu du profil publics (sinon réponse vide). Jeu gratuit : absent tant qu'il n'a pas été lancé |
| `robrunstatus.com/api/status.json`, `/api/ccu.json`, `/api/server-estimate?id=…` | État des serveurs, ouverture et wipe estimés d'un serveur de jeu | CC BY 4.0, crédit « Data: ROB RUN Status (robrunstatus.com) », 1 requête par minute. `server-estimate` répond `not_reported` pour un serveur inconnu |
| `robrunstatus.com/data/kefir-notices.csv`, `/incidents.xml` | Avis de redémarrage et incidents | CC BY 4.0 |
| `robrunwiki.com/data/items.csv`, `weapons.csv`, `map-points.csv` | 563 objets avec prix de revente, 46 armes, 927 points sans coordonnées | Usage permis en citant « ROB RUN Wiki » avec lien. Interdit de copier ou d'intégrer leur carte et leurs calculateurs |
| `robrunwiki.com/en/robberies/` et ses pages, `/en/buildings/` et ses pages (HTML, relu chaque jour par le bot) | 7 braquages et événements (lieu, statut, ce qu'il faut pour commencer) ; 38 bâtiments, dont 21 à portes verrouillées : outil ou clé de chaque porte, ce qu'elle cache, ce qu'il faut apporter (« Bring: Mini Drill ×3 », « USB Hacking Tool — 2 points per computer »). Pas de source structurée : le JSON-LD ne liste que les pages, les CSV ne couvrent pas les portes. Date de vérification et version du jeu sur les pages de braquage (« Data checked: … · game version 0.7.0 ») ; les pages des bâtiments n'ont que la date du pied de page | Relevé du 6 décembre 2026 (`/en/data/`) : données, tableaux et textes réutilisables en nommant « ROB RUN Wiki » avec un **lien actif vers la page d'où vient l'information** (pas l'accueil), en indiquant la version du jeu quand un chiffre peut vieillir (0.7.0) et en disant ce qui a été modifié. Interdit de copier ou d'intégrer leurs calculateurs, leur carte interactive, leurs schémas, leur mise en forme et leur code. `robots.txt` : `Allow: /`. Le bot ne garde que les faits, traduits et reformatés, jamais les prix |

Aucune statistique de joueur n'est publique : ni succès, ni stats, ni classements Steam. Seul le temps de jeu du
compte est lisible (`GetOwnedGames`). Tout ce qui touche aux performances en jeu est donc déclaratif ou mesuré par
le bot (temps de jeu par session, activité). Aucune API officielle Kefir.
D'autres API de fans existent sans licence ni documentation : ne pas en dépendre sans l'accord de leurs auteurs.
Les dépôts GitHub nommés « rob run » sont presque tous des triches ou des malwares : ne rien réutiliser.

## Économie

- Notoriété, objets volés : ×1,00 / 1,10 / 1,20 / 1,35 / 1,50 aux niveaux 1 à 5. Cargo : ×1,00 / 1,05 / 1,10 / 1,15 /
  1,25. Niveau de départ : 1 en trio, 2 en duo, 4 en solo. [Fan, concordant]
- Culture : 60 min par cycle. Ventilateur +12 %, pompe à eau +14 %, lampe UV +24 % ; 40 min avec les trois. [Fan]
- Labo : réacteur I 4 cycles de 15 min, II 6 cycles de 9 min, III 8 cycles de 6 min. Congélation environ 6 min. [Fan]
- Ouverture de cargo : 30 min, 60 min pour les coffres. Outils −20 % chacun. [Fan]
- Blanchiment : environ 162 000 $ par heure au bureau nu, continue hors ligne. [Fan, estimation]

## Braquages

28 cibles. Temps pour tout ouvrir et butin garanti [Fan, build du 20 novembre] :

| Cible | Butin | Temps | Matériel |
|---|---|---|---|
| Looty Bay Bank | 424 000 $ | 6 min 18 s | ID Card, Drill, Mini Drill |
| Police Station | 74 320 $ | 3 min 02 s | Keycard, ID Card, Mini Drill |
| Strip Club | 32 840 $ | 2 min 11 s | Room Key, Safe Key, Mini Drill |
| Grand Hotel | 30 956 $ | 2 min 03 s | Keycard, Mini Drill, Jammer |
| Cottage No. 3 | 21 904 $ | 2 min 14 s | Mini Drill |
| Gas Station | 13 300 $ | 3 min 15 s | Room Key, Safe Key, Mini Drill |
| Cottage No. 5 | 8 504 $ | 1 min 14 s | Mini Drill |
| Art Gallery | 5 300 $ | 2 min 00 s | Keycard, Mini Drill, Glass Cutter |

La ville fonctionne par matchs : pas de réapparition de butin ni de délai de braquage par serveur de jeu. [Officiel]

## Raids de bases

- Pas de protection hors ligne. Les décodeurs ne s'achètent pas. [Officiel]
- Défense d'un bâtiment = valeur nue + fusibles (+1 / +3 / +5). Décodeurs : −1 / −3 / −5, 12 s par pose. [Fan]
- L'alarme la plus haute prévient le propriétaire et son clan, en jeu seulement et aux seuls joueurs connectés. Un
  relais Discord est donc le seul moyen de prévenir les absents. [Fan]
- Depuis le 4 décembre, le pseudo du propriétaire d'une colonie est caché hors de son groupe et de son clan. [Officiel]
- En jeu, une base se repère par son district, nommé avec son niveau (T1, T2 ou T3 ; par exemple « Fall Rock T2 »),
  et son numéro de colonie (1 à 51). Le numéro de la base (terrain) n'est pas visible en jeu. Les noms des
  districts ne sont pas documentés : le bot les apprend des déclarations. (Source : joueur du clan, 5 décembre
  2026.)

## Conflits

Lecture de la configuration du jeu, non mesurée en jeu, décalage par serveur possible. [Fan]

- Commerces, 6 fenêtres par jour (UTC) : ouverture des enchères à 01, 05, 09, 13, 17 et 21 h, fin 2 h 30 plus tard,
  combat 1 h après, pour 30 min. Seuls les deux plus gros enchérisseurs combattent.
- 22 commerces. Niveau 1 : 3v3, mise 50 000 $. Niveau 2 : 6v6, 100 000 $. Niveau 3 : 12v12, 200 000 $.
- Districts : 12v12, revendications de 07 à 16 h UTC, combat à 18 h par défaut.

## Outils existants

Le bot RobRun FR (robrunfr.fr) couvre équipes de 3 avec vocal, rappels de wipe, fiches de braquage, revente et carte.
Aucun outil de gestion de clan (effectif, bases, alertes, ops, présences) n'a été trouvé.
