# Spécification

Bot Discord et site web de gestion de clan pour ROB RUN. Ce document fixe ce qui a été décidé ; le vocabulaire est
dans [`GLOSSARY.md`](../GLOSSARY.md), les faits sur le jeu et les sources de données dans
[`recherche-rob-run.md`](recherche-rob-run.md).

## Cadre

- Architecture : Rust (Twilight, sqlx/SQLite, axum), site React servi par le bot, image Docker (Northflank).
- Multi-serveurs Discord : toute donnée est bornée à son serveur (`guildId`). Rien de propre à un clan dans le code :
  nom, logo, bannière, couleurs et noms des rangs se règlent par serveur.
- Français, heure de Paris, tutoiement sur Discord.
- Dépôt privé pendant la construction, rendu public après le lot 1. Licence MIT.

## Rangs et droits

- Rangs du clan : Soldat < Lieutenant < Lead, puis admin (« Gérer le serveur »). Chaque action a un niveau, réglable
  par serveur (`/config permission`).
- Modo : rôle à part, tickets et sanctions seulement.
- Capitaine : attribut d'une équipe, droits limités à cette équipe.
- Données sensibles (bases, cibles, notes sur les clans, serveur de jeu du cycle) : visibles à partir de Soldat,
  sur Discord comme sur le site. Le journal du staff note qui les exporte ou les modifie.

## Interface Discord

- Un panneau permanent par salon, en Components V2, avec boutons et menus. Aucune commande à retenir pour l'usage
  courant ; les commandes existent en doublon, avec autocomplétion.
- Réponses visibles par la personne seule, formulaires pré-remplis.
- `/aide` ne montre que ce que le rang permet.
- Chaque panneau porte un bouton « Ouvrir sur le site ».
- Assistant d'installation : propose catégories, salons, rôles et panneaux, laisse décocher ou rattacher à l'existant.
  `/config etat` signale ce qui manque.

## Lot 1

### Tickets
Repris à l'identique (messages privés, prise en charge, logs sur le site). Ils servent aussi aux candidatures : un
Lead accepte d'un bouton, le bot pose le rôle Soldat et lance l'accueil Steam. Pas de période d'essai.

### Liaison Steam
- Voie normale : bouton « Lier mon compte », connexion Steam officielle (OpenID) sur le site. Compte prouvé.
- Secours : `/steam lier <profil>`, réservé au staff pour corriger.
- Profil privé détecté : marche à suivre en message privé, bouton « Revérifier ».
- Accueil en message privé à l'arrivée du rôle Soldat, relances à J+1 et J+3.
- Sans liaison : pas de vocal à la demande, pas d'inscription en équipe.
- Lien masquable aux autres membres, toujours visible du staff. Tableau « liés / manquants » réservé aux Lieutenants.
- Le temps de jeu est suivi pour tout membre lié, et le message d'accueil le dit. Un membre qui quitte le clan voit
  ses données supprimées.

### Qui est en jeu
- Panneau rafraîchi chaque minute, regroupé par équipe, avec l'indicateur « trio complet en jeu ».
- Membres en vocal marqués, avec le salon.
- Sessions de jeu enregistrées : temps de jeu par membre, par jour et par cycle.
- Site : carte de chaleur des heures de connexion du clan.
- Abonnement personnel « préviens-moi quand mon équipe se connecte ».
- Inactivité : simple filtre sur le site, pas d'alerte automatique.

### Cycle
- Un Lead déclare le serveur de jeu du cycle (identifiant, nom). Le wipe est calculé (ouverture + 7 jours), avec
  l'estimation de robrunstatus.com quand elle existe et la saisie manuelle en secours.
- Panneau « Serveur du clan » avec compte à rebours.
- Vote pour le prochain serveur de jeu.
- Frise J1 à J7 avec les objectifs du jour fixés par le staff.
- Rappels 24 h et 1 h avant le wipe, plus « convertis ton argent » avec le calcul des années de prison.
- Bilan publié au wipe, cycle archivé et consultable sur le site.
- Plusieurs serveurs de jeu suivis à la fois.

### Équipes
- 3 titulaires, un capitaine, plusieurs remplaçants. Un membre est titulaire d'une seule équipe par serveur de jeu,
  remplaçant d'autant qu'il veut. Réserve du clan pour les membres sans équipe.
- Panneau : Rejoindre, Quitter, Créer, Mon équipe, Staff.
- Reconduction en un clic au cycle suivant. Bouton staff « Compléter automatiquement ».
- Nom et couleur d'équipe, créneau horaire habituel par joueur. Pas de poste par joueur.
- Vocal privé à 3 places et fil d'équipe créés automatiquement, supprimés au wipe.
- Site : composition par glisser-déposer pour le staff.

### Vocaux
Un seul mécanisme pour les vocaux temporaires : vocal à la demande, vocal d'op, vocal de défense. Supprimés quand ils se vident. Le vocal d'équipe, lui, dure tout le cycle (voir Équipes) : le trio retrouve toujours son salon.

## Lot 2

- **Ops et présences** : conflit de commerce, district, braquage, raid, défense. Création en trois clics par un
  Lieutenant. Réponses Présent, Absent, Retard, vue par équipe. Phases de conflit minutées avec rappels. Composition
  par trios entiers, places manquantes signalées, remplaçants proposés. Vocal d'op, résultat à la clôture, absences
  déclarées prises en compte, assiduité et export calendrier sur le site.
- **Alerte raid** : bases déclarées une fois par cycle, alerte en un clic. Rôle « Défense » que chacun active ou
  coupe, joueurs en jeu prévenus d'abord, tout le clan après 60 secondes sans réponse. « J'arrive », vocal de défense,
  clôture avec issue et clan attaquant, délai anti-abus, historique.
- **Cibles de raid** : formulaire guidé à partir de captures, fiche par cible dans un forum, statut (repérée,
  planifiée, raidée, vide), vote d'intérêt, conversion en op, clôture au wipe, galerie sur le site.
- **Clans adverses** : statut allié, trêve, neutre, hostile, tag, notes du staff, historique des affrontements.
- **Minuteurs de production** : culture, labo, congélateur, ouverture de cargo, blanchiment. Améliorations mémorisées,
  message privé à l'échéance avec « Relancer », plusieurs minuteurs nommés, tableau du clan. Durées modifiables sans
  redéploiement.
- **Recherche de mates** : activités prédéfinies, vocal quand le groupe est complet, abonnement par activité,
  suggestion des joueurs en jeu sans équipe connectée.
- **Notifications personnelles** : chaque type réglable (message privé, mention, rien), heures de silence, défauts
  fixés par le staff. Les rappels d'op restent imposés à qui a répondu Présent.
- **Sanctions** : avertir, noter, lever. Historique visible du staff. Aucune exclusion automatique.

## Lot 3

- **Encyclopédie** : prix de revente avec calculateur de sac selon la notoriété, trocs de Lenny, braquages avec
  liste de matériel et bouton « Lancer en op », clés, liens vers les cartes. Données corrigeables depuis le site,
  chaque fiche datée. Calculateurs : années de prison, décodeurs, blanchiment, rentabilité.
- **Bons plans** : proposés par les membres, validés par le staff, classés et consultables.
- **Annonces** : patch notes Steam au rendu propre, résumé facultatif rédigé par un Lead. Pas de résumé par IA.
- **Stats et classements** : temps de jeu, assiduité, défenses rejointes, temps de réponse, années de prison déclarées,
  résultats collectifs. Classements par cycle et de tous les temps, distinctions de fin de cycle.
- **Écran de guerre** : vue plein écran pour un second moniteur pendant une op.

## Site

Accueil en direct, équipes, cycles, ops et présences, bases et cibles, clans, membres et fiches, classements,
encyclopédie et bons plans, tickets, permissions, configuration, journal du staff. Connexion Discord pour entrer,
connexion Steam pour lier. Page publique facultative du clan (nom, logo, texte, effectif, bouton « Postuler »), sans
donnée sensible. Installable sur mobile.

## Essais

Serveur Discord de test à part, bot de test distinct de la production, clé d'API Steam et jetons dans un `.env`
local.
