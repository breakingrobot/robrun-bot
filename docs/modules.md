# Configurer et utiliser les modules

## Les commandes

| Commande | Pour qui | Contenu |
|---|---|---|
| `/aide` | Tout le monde | Ce que ton rang permet, et rien d'autre : commandes, boutons de panneau, réglages pour « Gérer le serveur ». Hors du clan : comment postuler. |
| `/config <module>` | « Gérer le serveur » | Réglages de chaque module, **une fois par serveur**. Sans option, affiche la configuration actuelle. `/config installer` lance l'[assistant d'installation](#assistant-dinstallation), `/config etat` fait le [point sur tous les modules](#état-de-la-configuration). |
| `/cycle …` | Selon l'action, voir [Cycle](#cycle) | Serveur de jeu du clan, wipe, objectifs du jour, vote du prochain serveur. |
| `/steam …` | Selon l'action, voir [Steam](#steam) | Liaison du compte, profil et temps de jeu, visibilité, alerte. |
| `/equipe …` | Selon l'action, voir [Équipes](#équipes) | Rejoindre, quitter, créer, gérer une équipe ; réserve ; créneau habituel. |
| `/op …` | Selon l'action, voir [Ops](#ops) | Créer, clore ou annuler une op ; ops prévues ; absences. |
| `/raid …` | Selon l'action, voir [Alerte raid](#alerte-raid) | Base de son équipe, alerte, rôle Défense, clôture. |
| `/cible …` | Selon l'action, voir [Cibles de raid](#cibles-de-raid) | Repérer une base adverse, statut, intérêt, op de raid. |
| `/clan …` | Selon l'action, voir [Clans adverses](#clans-adverses) | Statut, tag, notes du staff et affrontements des clans adverses. |
| `/minuteur …` | Selon l'action, voir [Minuteurs](#minuteurs-de-production) | Minuteurs de production, améliorations, tableau du clan, durées de référence. |
| `/mates …` | Selon l'action, voir [Recherche de mates](#recherche-de-mates) | Chercher des mates, rejoindre, quitter, clore, abonnements. |
| `/notifications …` | Selon l'action, voir [Notifications personnelles](#notifications-personnelles) | Message privé, mention ou rien pour chaque type ; heures de silence ; défauts du serveur. |
| `/sanction …` | Staff et rôle Modo, voir [Sanctions](#sanctions) | Avertir, noter, lever, historique d'un membre. |
| `/encyclopedie …` | `encyclopedie.consulter`, voir [Encyclopédie](#encyclopédie) | Braquages (et « Lancer en op »), matériel selon [ROB RUN Wiki](#matériel-selon-rob-run-wiki), fiches, revente, calculateurs. |
| `/bonplan …` | Selon l'action, voir [Bons plans](#bons-plans) | Proposer, parcourir, voter ; relire pour le staff. |
| `/annonces …` | Selon l'action, voir [Annonces](#annonces) | Dernières annonces Steam du jeu, résumé du staff, relevé immédiat, annonce libre du staff. |
| `/stats …` | Selon l'action, voir [Stats et classements](#stats-et-classements) | Classements, fiche d'un membre, années de prison. |
| `/infos …` | `infos.regler`, voir [Panneaux d'information](#panneaux-dinformation) | Modifier le règlement, l'aide ou le recrutement (formulaire), ouvrir ou fermer le recrutement, acceptations du règlement. |
| Clic droit → *Applications* | Voir [plus bas](#actions-au-clic-droit) | Raccourcis des tickets sur un membre ou un message. |

L'usage courant passe par les **panneaux** permanents (boutons et menus) ; les commandes en sont le doublon, avec
autocomplétion. `/config` n'apparaît qu'aux membres ayant « Gérer le serveur ». Les autres commandes sont visibles de
tous et vérifient le niveau de chaque action à l'exécution ([Permissions](#permissions)).

Les heures saisies sont en **heure de Paris** (`JJ/MM/AAAA HH:MM`) ; les dates affichées s'adaptent au fuseau de
chacun.

**Ouvrir sur le site** : si le [site](site-web.md) est configuré, un bouton 🌐 sous les réponses et les panneaux
ouvre la page correspondante.

**En cas de refus**, le message donne le niveau requis et le tien, et la commande pour s'en sortir : rôle membre
à régler, ou, pour « Gérer le serveur », `/config permission action:… niveau:…` avec un bouton vers la page
Permissions du site. Une erreur inattendue affiche une courte **référence** (ex. `K7M2QD`), écrite aussi dans le
journal du bot : à donner à un admin pour retrouver l'erreur exacte.

## Permissions

Le **rôle Soldat** (rôle membre) est le passage obligé : sans lui (ou sans rôle Lieutenant ou Lead), une personne
n'a accès qu'à `/aide`, au lien de liaison Steam et à la déliaison de son propre compte, et **rien n'est enregistré à son nom** (liaison Steam, place en équipe,
vote, créneau). Seul « Gérer le serveur » passe outre, pour administrer.

```
/config permission role_membre:@Soldat     ← à régler en premier
```

Ensuite, chaque action a un **niveau** : Soldats, Lieutenants, Leads ou « Gérer le serveur ». Les niveaux
s'emboîtent : un Lead peut tout ce que peut un Lieutenant, qui peut tout ce que peut un Soldat.

| Niveau | Qui |
|---|---|
| Soldats | Rôle membre de `/config permission` (ou rôle Lieutenant ou Lead). |
| Lieutenants | Rôle lieutenant de `/config permission`, ou un membre qui a « Gérer les messages » sur le serveur (accordée dans un seul salon, elle ne compte pas). |
| Leads | Rôle lead de `/config permission`. |
| « Gérer le serveur » | Permission Discord. Elle ouvre toutes les actions, sauf les actions **strictes** (marquées « stricte » ci-dessous), où seuls les rôles comptent. |

```
/config permission                                          ← affiche tous les niveaux (✏️ = modifié)
/config permission action:cycle.objectifs niveau:Leads
/config permission action:cycle.objectifs niveau:Par défaut ← revient au niveau par défaut
```

L'action se choisit dans la liste proposée par Discord. Changer un niveau demande « Gérer le serveur ». Les pages du
site suivent les mêmes réglages, et chaque geste a le même effet depuis Discord et depuis le site.

| Action | Module | Ce qu'elle permet | Par défaut |
|---|---|---|---|
| `steam.voir` | Steam | Voir qui est en jeu, les comptes liés et le temps de jeu | Soldats |
| `steam.lier_autrui` | Steam | Lier ou délier le compte Steam d'un autre membre | Leads |
| `cycle.voter` | Cycles | Proposer un serveur de jeu et voter pour le prochain | Soldats |
| `cycle.objectifs` | Cycles | Fixer les objectifs du jour | Lieutenants |
| `cycle.gerer` | Cycles | Déclarer le serveur du clan, corriger le wipe, clore un cycle | Leads |
| `equipe.rejoindre` | Équipes | Créer, rejoindre et quitter une équipe, s'inscrire à la réserve | Soldats |
| `equipe.gerer` | Équipes | Gérer toutes les équipes (compléter, supprimer, nommer le capitaine, reconduire) | Leads |
| `vocal.creer` | Vocaux | Ouvrir un vocal à la demande | Soldats |
| `op.repondre` | Ops | Voir les ops, y répondre et déclarer ses absences | Soldats |
| `op.creer` | Ops | Créer, clore ou annuler une op | Lieutenants |
| `op.assiduite` | Ops | Voir l'assiduité et les absences de tous les membres (site) | Lieutenants |
| `raid.alerter` | Alerte raid | Voir les bases, déclarer celle de son équipe, alerter, répondre « J'arrive » | Soldats |
| `raid.gerer` | Alerte raid | Corriger toute base, clore toute alerte, alerter sans délai anti-abus | Lieutenants |
| `raid.districts` | Alerte raid | Corriger le nom ou le niveau d'un district, fusionner un doublon, le retirer ([Districts](#districts)) (stricte) | Leads |
| `membre.fiche` | Membres | Fiche d'un autre membre sur le site ; voir les comptes Steam masqués | Lieutenants |
| `site.journal` | Site | Journal du staff sur le site | « Gérer le serveur » |
| `site.stats` | Site | Réservée aux statistiques du serveur (aucune page ne l'utilise pour l'instant) | « Gérer le serveur » |
| `ticket.candidature` | Tickets | Accepter ou refuser une candidature depuis le ticket ([Tickets](tickets.md#candidatures)) | Leads |
| `cible.voir` | Cibles de raid | Voir les cibles et leurs captures, en repérer, voter, corriger ses propres fiches (stricte) | Soldats |
| `cible.gerer` | Cibles de raid | Corriger toute fiche et son statut, exporter les cibles (CSV) (stricte) | Lieutenants |
| `clan.voir` | Clans adverses | Voir les clans adverses, les notes du staff et l'historique des affrontements | Soldats |
| `clan.gerer` | Clans adverses | Ajouter ou modifier un clan, écrire ou retirer une note, noter un affrontement | Lieutenants |
| `clan.statut` | Clans adverses | Changer le statut d'un clan (allié, trêve, neutre, hostile), supprimer sa fiche | Leads |
| `minuteur.utiliser` | Minuteurs | Lancer ses minuteurs, mémoriser ses améliorations, voir le tableau du clan | Soldats |
| `minuteur.regler` | Minuteurs | Modifier les durées de référence des minuteurs du serveur (journalisé) | Leads |
| `mates.chercher` | Recherche de mates | Chercher des mates, rejoindre un groupe, s'abonner aux activités | Soldats |
| `mates.gerer` | Recherche de mates | Clore toute recherche de mates | Lieutenants |
| `notifications.regler` | Notifications | Régler ses notifications personnelles et ses heures de silence | Soldats |
| `notifications.defauts` | Notifications | Fixer les notifications par défaut du serveur (journalisé) | Leads |
| `sanction.voir` | Sanctions | Voir l'historique des sanctions ([Sanctions](#sanctions)) ; le rôle Modo y donne aussi accès | Leads |
| `sanction.gerer` | Sanctions | Avertir un membre, noter un fait, lever une sanction ; le rôle Modo y donne aussi accès | Leads |
| `encyclopedie.consulter` | Encyclopédie | Consulter l'encyclopédie et ses calculateurs | Soldats |
| `encyclopedie.modifier` | Encyclopédie | Corriger les fiches et le barème de l'encyclopédie (site) | Lieutenants |
| `bonplan.proposer` | Bons plans | Voir les bons plans, en proposer, voter pour les plus utiles | Soldats |
| `bonplan.valider` | Bons plans | Valider, refuser ou retirer un bon plan | Lieutenants |
| `annonces.voir` | Annonces | Voir les annonces Steam du jeu et leur historique | Soldats |
| `annonces.gerer` | Annonces | Rédiger le résumé d'une annonce, vérifier Steam sans attendre | Leads |
| `stats.voir` | Stats | Voir les classements, les distinctions et les résultats du clan | Soldats |
| `stats.declarer` | Stats | Déclarer ses années de prison du cycle | Soldats |
| `stats.gerer` | Stats | Corriger les années de prison déclarées par un autre membre, même hors délai | Lieutenants |
| `site.page_publique` | Site | Activer et rédiger la [page publique](#page-publique) du clan (site) ; il faut aussi le rôle membre du clan pour enregistrer | « Gérer le serveur » |
| `accueil.regler` | Accueil | Régler les messages de [bienvenue et de départ](#accueil) (`/config accueil` ou page Configuration du site, journalisé) | « Gérer le serveur » |
| `annonces.publier` | Annonces | Publier une [annonce du staff](#annonce-libre-du-staff) dans un salon, au nom du bot (membre du clan, journalisé) ; l'auteur doit voir le salon, et pouvoir lui-même mentionner @everyone, @here ou le rôle qu'il pingue | Leads |
| `infos.regler` | Panneaux d'information | Rédiger le [règlement, l'aide et le recrutement](#panneaux-dinformation), ouvrir ou fermer le recrutement, voir qui a accepté le règlement ; il faut aussi le rôle membre du clan pour enregistrer | « Gérer le serveur » |

Le bouton **« J'accepte »** sous le règlement n'a pas de niveau : il est cliquable par **toute personne présente sur
le serveur**, car le règlement concerne tout le monde. Il pose le rôle d'acceptation (s'il est réglé et sûr) pour
tout le monde, mais le rôle membre reste le passage obligé pour l'enregistrement : la date d'acceptation n'est notée
que pour un **membre du clan** (et effacée à son départ du serveur). Une personne extérieure qui devient membre
reclique pour que sa date soit notée.

Le capitaine d'une équipe a des droits sur elle seule, quel que soit son rang ([Équipes](#équipes)).

Le **rôle Modo** est un rôle à part, hors des rangs : réglé avec `/config sanctions role_modo:@…`, il ouvre
`sanction.voir` et `sanction.gerer` à ses porteurs **du clan**, quel que soit leur rang, et rien d'autre
([Sanctions](#sanctions)). L'accès aux tickets se règle dans le module ticket (`inboxServerPermission`).

## Cycle

Un cycle suit un serveur de jeu du clan, de son ouverture à son wipe (sept jours). Plusieurs serveurs de jeu
peuvent être suivis à la fois.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/cycle ouvrir serveur: [nom:] [ouverture:] [wipe:]` | `cycle.gerer` | Déclare le serveur de jeu (`eu-01810` devient `EU-0 1810`). Le wipe saisi l'emporte ; sinon il est calculé (ouverture + 7 jours) ; sans l'un ni l'autre, il est pris sur l'estimation de ROB RUN Status (refus si le serveur y est inconnu). |
| `/cycle wipe serveur: [date:]` | `cycle.gerer` | Corrige le wipe (sans date : estimation). |
| `/cycle clore serveur: [bilan:]` | `cycle.gerer` | Clôt le cycle avant son wipe ; publie le bilan (par défaut). Les équipes sont figées dans l'archive ; si c'était le dernier cycle ouvert, le vote du prochain serveur repart de zéro. |
| `/cycle objectif jour: [texte:]` | `cycle.objectifs` | Objectif d'un jour (J1 à J7, 100 caractères) ; sans texte, le retire. |
| `/cycle proposer serveur: [nom:]` | `cycle.voter` | Propose un serveur de jeu pour le prochain cycle (proposer ne vote pas). |
| `/cycle voter serveur:` | `cycle.voter` | Donne sa voix ; elle quitte la proposition précédente. |
| `/config cycle` | « Gérer le serveur » | Salon du panneau « Serveur du clan », salon des rappels et du bilan, rôle mentionné. |

Panneau « Serveur du clan » : compte à rebours jusqu'au wipe, frise J1 à J7 avec les objectifs, vote du prochain
serveur. Rappels 24 h et 1 h avant le wipe (avec « convertis ton argent ») dans le salon d'annonce, et en plus, pour
qui l'a choisi, en message privé ou par mention ([notifications](#notifications-personnelles), rien de plus par
défaut) ; bilan publié au wipe, puis le cycle passe à l'archive, consultable sur le site.

## Steam

Liaison du compte Steam, panneau « Qui est en jeu » et temps de jeu. La relève interroge Steam chaque minute si
`STEAM_API_KEY` est réglée (sans clé : liaison possible, mais ni présence ni temps de jeu).

**Temps total Steam** : Steam ne publie aucune statistique de ROB RUN, seulement le temps de jeu du compte. Une fois
par jour, chaque membre du clan lié est relevé (`GetOwnedGames`, étalé sur la journée : quelques comptes par minute,
bien sous la limite de l'API) : temps total et temps des 2 dernières semaines, gardés au dernier relevé. Il faut que
les **détails de jeu** du profil soient publics ; sinon le membre apparaît « détails de jeu privés sur Steam ». Ce
relevé s'affiche à côté du temps mesuré par le bot, qui reste la source des cycles, des jours, des classements par
période et de la carte de chaleur. Rien sans `STEAM_API_KEY`. Un compte dont le relevé échoue (réponse illisible,
erreur de Steam) est retenté une heure plus tard, après les autres ; si Steam refuse la clé ou limite les appels, le
relevé reprend à la minute suivante. Le site n'est prévenu que lorsqu'un chiffre change.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/steam lier` | Soldats | Lien vers la connexion Steam du site (compte prouvé). Avec `profil:` (adresse, SteamID64, code ami ou nom personnalisé) et `membre:` : saisie par le staff (`steam.lier_autrui`), journalisée. |
| `/steam delier [membre]` | Chacun le sien ; `steam.lier_autrui` pour les autres (journalisé) | Efface la liaison, la présence, le temps de jeu et le temps total relevé. |
| `/steam profil [membre]` | `steam.voir` | Compte, état, temps de jeu sur 7 jours et sur le cycle en cours, temps total Steam et 2 dernières semaines (Steam). Détails de jeu privés : la marche à suivre sur son propre profil, l'état seul sur celui d'un autre. Un compte masqué n'est montré qu'à son titulaire et à `membre.fiche`. |
| `/steam visible actif:` | Soldats | Masque ou montre son compte aux autres membres (absent du panneau une fois masqué). |
| `/steam alerte actif:` | Soldats | Prévenu quand un coéquipier (équipe d'un cycle en cours) lance ROB RUN : message privé par défaut, ou mention dans le fil de l'équipe selon ses [notifications](#notifications-personnelles) ; une fois par coéquipier, pas de second message dans l'heure. |
| `/config steam` | « Gérer le serveur » | Salons des panneaux « Qui est en jeu » et « Lier ton compte Steam », accueil en message privé. |

Messages privés : marche à suivre (avec « Revérifier ») quand un profil lié passe en privé, une fois par passage ;
accueil à l'arrivée du rôle membre sans compte lié, relancé à J+1 et J+3.

Panneau « Qui est en jeu » : membres liés regroupés par équipe des cycles en cours, avec « 🔥 trio complet en jeu »
(trois membres de l'équipe en jeu, remplaçants compris) ; l'en-tête compte les membres en vocal. Les comptes masqués
n'y figurent pas.

**Départ du serveur** : quand un membre quitte le serveur Discord, ses données de ce serveur sont effacées d'un coup
(liaison Steam, présence, sessions et temps de jeu, temps total relevé sur Steam, accueil, alertes, vote du prochain serveur, créneau, années de prison déclarées, places en
équipe et en réserve des cycles en cours, places et abonnements de la recherche de mates ; ses recherches encore ouvertes sont closes, les autres membres
libérés). L'historique des recherches garde le nom de qui les a lancées, comme le journal. Un capitaine qui part laisse sa place comme s'il quittait l'équipe (plus
ancien titulaire, à défaut plus ancien remplaçant) ; une équipe vidée est dissoute avec son vocal et son fil. Le
journal du staff et la composition des cycles archivés restent. Perdre le rôle Soldat sans quitter le serveur
n'efface rien. Un départ survenu pendant un arrêt du bot est rattrapé dans les 10 minutes, une fois la liste des
membres du serveur reçue en entier.

Un membre en vocal porte « 🔊 #salon » sur le panneau si le salon est visible du rôle membre, « 🔊 vocal privé »
sinon (vocal d'équipe…). Sur le site, le nom du salon n'apparaît qu'à qui le voit sur Discord.

## Équipes

Panneau permanent réglé avec `/config equipes salon:#…`, mis à jour sur place : pour chaque cycle en cours, les
équipes (nom, couleur, capitaine, titulaires, remplaçants, créneau habituel de chacun) et la réserve. Boutons
**Rejoindre**, **Quitter**, **Créer**, **Mon équipe**, **Réserve**, **Mon créneau** et **Staff** ; les mêmes gestes
existent en commandes `/equipe …`. S'inscrire (équipe ou réserve) demande un compte Steam lié.

| Qui | Peut |
|---|---|
| Membre (`equipe.rejoindre`) | Créer une équipe, rejoindre (titulaire d'une seule équipe par serveur de jeu, remplaçant d'autant que voulu), quitter, entrer dans la réserve ou en sortir, donner son créneau |
| Capitaine | Sur son équipe seulement : nom et couleur, nommer un autre capitaine, retirer un membre |
| Staff (`equipe.gerer`, leads par défaut) | Tout cela sur toutes les équipes, plus compléter automatiquement depuis la réserve, supprimer, reconduire les équipes du cycle précédent |

Réglages facultatifs : `/config equipes categorie_vocaux:…` crée un vocal privé de 3 places par équipe, ouvert à ses
membres, et `salon_fils:#…` un fil privé. Leurs droits suivent les membres ; ils sont supprimés avec l'équipe, et au
plus tard 5 minutes après la clôture de son cycle.

## Ops

Une op est un rendez-vous du clan : **conflit de commerce**, **conflit de district**, **braquage**, **raid** ou
**défense**. `/config ops salon:#…` règle le salon des ops : un panneau y liste les ops prévues (boutons
**Nouvelle op** et **Mes absences**), et chaque op y est publiée avec son fil de discussion. Le message de l'op
porte **Présent**, **Retard** et **Absent**, et se met à jour à chaque réponse.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/op creer type: heure: [date:] [titre:] [effectif:] [serveur:]` | `op.creer` | Crée l'op (heure de Paris, `JJ/MM/AAAA` et `HH:MM`, aujourd'hui par défaut ; 30 jours à l'avance au plus). Pour un conflit, l'heure est celle du combat. `serveur:` choisit le cycle quand plusieurs sont en cours. |
| `/op clore op: issue: [note:]` | `op.creer` | Réussie ou échouée, avec une précision (butin, adversaire…). Journalisé. |
| `/op annuler op:` | `op.creer` | L'op n'a pas lieu : ses réponses restent, elle ne compte pas dans l'assiduité. Journalisé. |
| `/op liste` | `op.repondre` | Ops prévues et sa propre réponse. |
| `/op absence du: [au:] [motif:]` | `op.repondre` | Déclare une absence (60 jours au plus) : chaque op prévue ces jours-là compte le membre **Absent** d'office. Il peut toujours répondre autrement sur une op. |
| `/op absences` | `op.repondre` | Ses absences en cours et à venir, avec de quoi en retirer une. |
| `/config ops [salon:] [categorie_vocaux:] [sans_vocaux:]` | « Gérer le serveur » | Salon du panneau et des ops, catégorie des vocaux d'op ; `sans_vocaux:true` retire la catégorie (plus de vocal d'op). |

- **Phases des conflits**, déduites de l'heure du combat. Commerce : enchères de 3 h 30 à 1 h avant le combat,
  puis pause, puis combat de 30 min. District : revendications de 07 h à 16 h UTC le jour du combat, puis pause,
  puis combat de 30 min. Le formulaire propose le prochain créneau de combat ; chaque phase est annoncée dans le
  fil de l'op.
- **Effectif** : 3, 6 ou 12 pour le commerce, 12 pour le district, libre pour les autres types (30 au plus).
- **Composition** : si l'op suit un cycle en cours, son message montre les trios des équipes. Une équipe complète
  son trio avec ses propres remplaçants qui viennent ; les places encore libres reçoivent des propositions, prises
  dans la réserve puis parmi les membres qui viennent sans équipe. Elle suit les réponses et les changements
  d'équipe.
- **Rappels** : message privé 1 h puis 15 min avant le début (le combat pour un conflit) à ceux qui ont répondu
  Présent ou Retard, **imposé** (ni réglage ni heures de silence ne le coupent) ; à 1 h, le rôle membre est mentionné
  dans le fil.
- **Vocal d'op** : avec `categorie_vocaux:`, un vocal est créé 30 min avant le début. Il est supprimé à la clôture
  ou à l'annulation, et au plus tard 6 h après le début. Si Discord refuse de le supprimer, le bot réessaie chaque
  minute pendant 1 h, puis l'oublie (à supprimer à la main).
- **Assiduité** (site, `op.assiduite`) : pour chaque membre, ses réponses aux ops closes de la période (annulées
  exclues), les ops sans réponse et la part des ops où il est venu.
- **Écran de guerre** : si le site est configuré, le message d'une op ouverte porte, à côté de 🌐 **Ouvrir sur le
  site**, un bouton 🖥️ **Écran de guerre** qui ouvre l'[écran de guerre](#écran-de-guerre) sur cette op.

## Alerte raid

Une base attaquée, et le clan prévenu en quelques secondes. `/config raid salon:#… role_defense:@…` règle le salon
d'alerte et le rôle **Défense** (qui veut être prévenu des raids). Chaque membre se le donne d'un clic : le bot
refuse donc, au réglage comme à l'activation, @everyone, un rôle d'intégration, le rôle d'un rang ou des Modos et tout
rôle qui donne une permission de modération ou d'administration. Un panneau y liste les bases des équipes du cycle
et les alertes en cours, avec les boutons **Alerte raid**, **Base de mon équipe** et **Rôle Défense**.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/raid base district: colonie: [niveau:] [equipe:]` | `raid.alerter` (titulaire de l'équipe) | Déclare ou corrige la base de son équipe : district nommé avec son niveau (voir [Districts](#districts)), colonie (1 à 51). Une base par équipe et par cycle ; deux équipes peuvent partager une colonie. Avec `raid.gerer`, `equipe:` vise n'importe quelle équipe. Journalisé. |
| `/raid district district: [nom:] [niveau:] [supprimer:]` | `raid.districts` | Corrige le nom ou le niveau d'un district ; le nom d'un autre district fusionne les deux (ses bases et cibles passent dans celui qui existait, qui garde son nom et son niveau sauf `niveau:` donné). L'option `supprimer` retire un district qui ne sert plus. Une correction qui ne change rien n'écrit rien. Journalisé. |
| `/raid alerte [base:]` | `raid.alerter` | Lance l'alerte sur une base (par défaut celle de son équipe). N'importe quel membre peut alerter sur n'importe quelle base. Journalisé. |
| `/raid bases` | `raid.alerter` | Bases du cycle, alertes en cours et les cinq dernières alertes closes. |
| `/raid defense` | `raid.alerter` | Active ou coupe son rôle Défense. |
| `/raid clore alerte: issue: [attaquant:]` | Qui a lancé l'alerte, un défenseur, ou `raid.gerer` | **Repoussé**, **Base raidée** ou **Fausse alerte**, avec le clan attaquant (60 caractères). Journalisé. |
| `/config raid [salon:] [role_defense:] [categorie_vocaux:] [sans_vocaux:] [delai_base:] [alertes_par_heure:]` | « Gérer le serveur » | Salon du panneau et des alertes, rôle Défense, catégorie des vocaux de défense ; `sans_vocaux:true` retire la catégorie. Délais anti-abus (voir plus bas). |

- **Message de l'alerte** : publié dans le salon d'alerte avec la base visée, qui l'a lancée, les défenseurs qui
  arrivent, et les boutons **J'arrive** et **Clore**. Il se met à jour à chaque réponse et à la clôture.
- **Escalade** : les porteurs du rôle Défense **du clan** et **vus en jeu** (compte Steam lié) sont prévenus selon
  leurs [notifications](#notifications-personnelles) : message privé (par défaut), mention dans le salon d'alerte, ou
  rien (pendant leurs heures de silence aussi). Au bout d'**une minute** sans « J'arrive », tout le rôle Défense est
  mentionné. Si personne n'a été prévenu (aucun défenseur en jeu, ou tous en « Rien » ou en silence), le rôle est
  appelé tout de suite ; sans rôle Défense réglé, c'est le rôle membre qui
  est appelé. Celui qui lance l'alerte n'est pas prévenu de la sienne.
- **Anti-abus** : pas de nouvelle alerte sur une base tant qu'une y est ouverte, ni dans les 5 minutes qui suivent
  sa clôture (`delai_base:`, 0 à 60) ; 3 alertes par heure et par personne au plus (`alertes_par_heure:`, 1 à 20).
  `raid.gerer` passe outre les deux délais, pas la règle d'une alerte ouverte par base.
- **Vocal de défense** : avec `categorie_vocaux:`, un vocal « 🛡️ Défense <équipe> » est créé à l'alerte et
  supprimé à la clôture. Si Discord refuse de le supprimer, le bot réessaie pendant 1 h, puis l'oublie.
- **Clôture d'office** : une alerte oubliée se clôt seule au bout de **2 h**, sans issue (« close d'office »).
- **Rôle Défense** : le bot le pose et le retire lui-même ; il lui faut « Gérer les rôles » et un rôle placé
  au-dessus du rôle Défense (@everyone est refusé). Quelqu'un qui n'est plus du clan n'est plus prévenu, et peut
  toujours couper son rôle (bouton, `/raid defense`, site) ; seul l'activer demande d'être du clan.

### Districts

En jeu, une base se repère par son **district**, nommé avec son niveau (« Fall Rock T2 »), et son numéro de
**colonie** (1 à 51). Le numéro de terrain n'est pas visible en jeu : le bot ne le demande pas. Bases et cibles
s'affichent « Fall Rock T2 · colonie 12 ».

- **Liste du serveur** : chaque serveur Discord a sa liste de districts, alimentée par les déclarations (bases et
  cibles, depuis Discord ou le site). Un nom nouveau s'ajoute avec son niveau : `district:Fall Rock T2`, ou
  `district:Fall Rock` et `niveau:T2` (seul « T1 » à « T3 » en fin de nom compte comme niveau).
  L'option `district:` propose les districts connus (autocomplétion). Un nom tient en 40 caractères : lettres,
  chiffres, espaces, tirets et apostrophes.
- **Plafond et ménage** : 50 districts par serveur au plus (« Liste des districts pleine » : le staff retire les
  doublons). Un district que plus aucune base ni cible n'utilise (une base déménage, une cible est corrigée)
  disparaît de lui-même ; une déclaration refusée (équipe inconnue, fiche close) n'en ajoute pas.
- **Niveau fixe** : le niveau d'un district connu ne se redemande pas ; un niveau différent est refusé, avec la
  commande à demander au staff (`/raid district`). Le premier déclarant fixe le niveau : la liste du site le
  montre au staff, pour le retrouver en cas d'erreur.
- **Correction** : `/raid district` (ou la section **Districts** du site) corrige une faute de frappe, fusionne un
  doublon et retire un district inutilisé (`raid.districts`, Leads par défaut, stricte : « Gérer le serveur » sans
  rang du clan n'y a pas accès). Les fiches de cibles ouvertes et le panneau du raid se mettent à jour.
- **Anciennes données** : une base ou une cible enregistrée avant les districts nommés reste lisible sous la forme
  « District 3 · colonie 12 » ; une nouvelle déclaration la passe au district nommé.

## Cibles de raid

Les bases adverses repérées pendant le cycle, une **fiche par cible** dans un salon forum. `/config cibles
forum:#cibles` règle le forum ; le bot y publie un panneau « 🎯 Cibles de raid : mode d'emploi » avec le bouton
**Nouvelle cible**. Sans forum, les cibles restent sur le [site](site-web.md).

| Commande | Pour qui | Contenu |
|---|---|---|
| `/cible nouvelle capture: nom: district: colonie: [niveau:] [clan:] [notes:] [serveur:] [capture2:] [capture3:] [capture4:]` | `cible.voir` | Repère une cible à partir de 1 à 4 captures (PNG, JPEG, WebP ou GIF, 5 Mo chacune) : nom (60 caractères), district nommé avec son niveau (voir [Districts](#districts)), colonie (1 à 51), clan supposé (60), notes (1 000). Plusieurs cibles peuvent partager une colonie. `serveur:` choisit le cycle quand plusieurs sont en cours. Ouvre sa fiche dans le forum. Dix cibles par personne et par heure au plus. Journalisé. |
| `/cible liste` | `cible.voir` | Les 20 cibles ouvertes les plus soutenues. |
| `/cible statut cible: statut:` | Auteur de la fiche, ou `cible.gerer` | **Repérée**, **Planifiée**, **Raidée** ou **Vide**. Journalisé. |
| `/cible interet cible:` | `cible.voir` | Ajoute ou retire son intérêt (un vote par membre). |
| `/cible modifier cible: [nom:] [district:] [niveau:] [colonie:] [clan:] [notes:]` | Auteur de la fiche, ou `cible.gerer` | Seules les options données changent ; pour vider un champ, bouton **Modifier** ou **Clan et notes** de la fiche. Journalisé. |
| `/cible op cible: heure: [date:]` | `op.creer` | Crée une op de **raid** « Raid · <nom> » sur le serveur de jeu de la cible (voir [Ops](#ops)) ; la cible passe **Planifiée**. Refusé tant qu'une op née de la cible est ouverte. Journalisé (création de l'op et conversion). |
| `/config cibles [forum:]` | « Gérer le serveur » | Salon forum des fiches (sans option : affiche le réglage). |

- **Formulaire guidé** : le bouton **Nouvelle cible** du panneau ouvre un formulaire avec l'envoi des captures, le
  nom et l'emplacement (le serveur de jeu se choisit d'abord s'il y a plusieurs cycles). Clan et notes se
  complètent ensuite par le bouton **Clan et notes** de la fiche.
- **Fiche** : titre « nom · Fall Rock T2 C12 » (district, niveau, colonie) (le statut est dans la fiche : Discord limite les renommages
  d'un fil), captures, emplacement, clan, notes, intéressés, op liée. Menu de statut et boutons **Intéressé**,
  **Modifier**, **Clan et notes**, **Lancer en op** et 🌐 (la fiche sur le site). Elle se met à jour à chaque geste,
  depuis Discord comme depuis le site.
- **Données sensibles** : les cibles sont visibles des Soldats (`cible.voir`), jamais hors du clan : les deux
  actions sont strictes, « Gérer le serveur » sans rang du clan n'ouvre ni la galerie, ni les captures, ni l'export.
  Les captures sont gardées par le bot (les liens Discord expirent) et servies au site aux seuls membres. Créations,
  corrections, statuts, conversions en op et exports sont journalisés ; les votes ne le sont pas et s'effacent au
  départ d'un membre (ses fiches soutenues et le panneau se mettent à jour).
- **Clôture au wipe** : quand un cycle se clôt, ses cibles passent en lecture seule (plus de vote, de statut ni
  d'op) ; la fiche est renommée « 🔒 … », archivée et verrouillée. Elles restent dans les archives du site (la
  galerie montre 200 cibles au plus, ouvertes d'abord ; l'export CSV les contient toutes).

## Clans adverses

Une fiche par clan croisé en jeu : nom, tag, statut (**allié**, **trêve**, **neutre**, **hostile**), notes du staff
et historique des affrontements. Les notes sont des données sensibles : visibles à partir de Soldat (`clan.voir`),
sur Discord comme sur le [site](site-web.md#clans) ; toute écriture est journalisée. Les réponses sont visibles de la
personne seule. Aucun réglage `/config` : le module est prêt dès le premier clan ajouté.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/clan liste [statut:]` | `clan.voir` | Clans par statut (hostiles d'abord), avec leur bilan. |
| `/clan voir clan:` | `clan.voir` | Fiche : statut et depuis quand, bilan, cinq dernières notes, cinq derniers affrontements. |
| `/clan ajouter nom: [tag:] [statut:]` | `clan.gerer` | Ajoute un clan, neutre par défaut ; un autre statut demande `clan.statut`. Nom (40 caractères) et tag (2 à 8 lettres ou chiffres, crochets facultatifs) uniques sur le serveur, sans tenir compte de la casse. Journalisé. |
| `/clan modifier clan: [nom:] [tag:] [sans_tag:]` | `clan.gerer` | Renomme le clan ou change son tag ; `sans_tag:Oui` le retire. Journalisé. |
| `/clan statut clan: statut:` | `clan.statut` | Change le statut. Journalisé (ancien et nouveau statut). |
| `/clan note clan: texte:` | `clan.gerer` | Écrit une note du staff (1 000 caractères). Journalisé, avec un extrait. |
| `/clan affrontement clan: issue: [date:] [heure:] [precision:]` | `clan.gerer` | Note un affrontement : **victoire**, **défaite** ou **match nul** pour nous. Sans date : maintenant ; date sans heure : midi (maintenant si c'est le jour même avant midi) ; heure sans date : aujourd'hui. Jamais dans le futur. Journalisé. |
| `/clan supprimer clan: confirmer:` | `clan.statut` | Supprime la fiche, ses notes et ses saisies (les alertes et les ops restent) ; rien sans `confirmer:Oui`. Journalisé. |

- **Historique** : les affrontements notés par le staff, plus ceux que le bot retrouve seul : les **alertes raid
  closes** (repoussée : victoire, base raidée : défaite ; une fausse alerte ne compte pas) dont le clan attaquant
  nomme le clan, et les **ops closes** (réussie : victoire, échouée : défaite ; une op annulée ne compte pas) dont le
  titre ou le résultat le nomment. « Nommer » : le tag en mot entier (`[KRAK]`, `krak` ; entre crochets seulement pour un tag de 3 caractères au plus, `[KRA]`, trop souvent un mot ordinaire sinon) ou le nom complet, mots entiers
  et dans l'ordre ; un mot du nom seul ne suffit pas. Les 500 dernières alertes et ops closes sont parcourues.
- Retirer une note ou un affrontement saisi se fait sur le site (journalisé) ; ceux des alertes et des ops ne se
  retirent pas : corrigez le clan attaquant ou le résultat à la source, ou le tag du clan.
- Un admin hors du clan (« Gérer le serveur » sans rang) lit les fiches mais n'écrit rien en son nom.

## Minuteurs de production

Culture, labo, congélateur, ouverture de cargo ou de coffre, blanchiment : chacun lance ses minuteurs, le bot
envoie un **message privé** à l'échéance avec un bouton **Relancer** (ou rien, selon les
[notifications](#notifications-personnelles) de chacun). `/config minuteurs salon:#…` publie le
**tableau du clan** (minuteurs en cours de tous, le plus proche d'abord) avec les boutons **Lancer un minuteur**,
**Mes minuteurs** et **Mes améliorations**.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/minuteur lancer type: [nom:] [minutes:]` | `minuteur.utiliser` | Lance un minuteur. Durée calculée avec ses améliorations et les durées de référence du serveur, ou saisie à la main (1 à 1440 minutes). Nom libre (40 caractères, par défaut le type) ; un nom déjà pris reçoit un numéro (« Culture 2 »). Dix minuteurs en cours au plus. |
| `/minuteur liste` | `minuteur.utiliser` | Ses minuteurs (en cours, puis terminés) et ses améliorations, avec de quoi en arrêter ou en relancer un. |
| `/minuteur arreter minuteur:` | `minuteur.utiliser` | Arrête (supprime) un de ses minuteurs. Possible même après avoir perdu le rôle membre. |
| `/minuteur relancer minuteur:` | `minuteur.utiliser` | Relance un de ses minuteurs à partir de maintenant (comme le bouton du message privé). |
| `/minuteur ameliorations [ventilateur:] [pompe:] [lampe_uv:] [reacteur:] [outils:]` | `minuteur.utiliser` | Mémorise ses améliorations ; sans option, les affiche avec la durée de chaque type. |
| `/minuteur clan` | `minuteur.utiliser` | Minuteurs en cours de tout le clan. |
| `/minuteur reglage [cle:] [valeur:]` | `minuteur.regler` | Durées de référence du serveur ; sans option, les affiche. Journalisé. |
| `/config minuteurs [salon:]` | « Gérer le serveur » | Salon du tableau du clan. |

- **Durées de référence** (réglables par serveur, sans redéploiement) : culture 60 min, labo 60 / 54 / 48 min
  selon le réacteur (I à III, cycles cumulés), congélateur 6 min, cargo 30 min, coffre 60 min, blanchiment
  60 min. Gains : ventilateur +12 %, pompe à eau +14 %, lampe UV +24 % de vitesse de culture (cumulés : 40 min
  avec les trois) ; chaque outil retire 20 % du temps d'ouverture (90 % au plus). Valeurs tirées de
  [la recherche](recherche-rob-run.md#économie).
- Un changement d'amélioration ou de durée de référence vaut pour les **prochains** minuteurs : ceux en cours
  gardent leur échéance. **Relancer** recalcule la durée, sauf pour un minuteur saisi à la main.
- **Message privé** : envoyé une seule fois, à 15 secondes près ; messages privés fermés, rien n'est renvoyé. Le
  minuteur passe alors « terminé » et reste deux jours pour être relancé, puis disparaît. Le bot revérifie le rôle
  membre à l'échéance : sans lui (perdu depuis le lancement), aucun message privé ne part, le minuteur passe
  « terminé » quand même.
- Relancer depuis le message privé demande d'être encore du clan et d'avoir `minuteur.utiliser` sur ce serveur.
- Minuteurs et améliorations sont des données personnelles : effacées au départ du serveur.

## Recherche de mates

Personne avec qui jouer ? Un membre lance une recherche pour une activité, d'autres prennent une place ; quand le
groupe est complet, un vocal s'ouvre. `/config mates salon:#…` règle le salon : un panneau y liste les recherches en
cours, avec les boutons **Chercher des mates** et **Mes abonnements**, et chaque recherche y est publiée.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/mates chercher activite: [joueurs:] [precision:]` | `mates.chercher` | Lance une recherche : activité prédéfinie, joueurs voulus, lanceur compris (2 ou 3, par défaut la taille habituelle de l'activité), précision libre (100 caractères). Les abonnés de l'activité sont appelés ; la réponse liste les joueurs en jeu sans équipe connectée. Journalisé. |
| `/mates rejoindre recherche:` | `mates.chercher` | Prend une place dans une recherche en cours. |
| `/mates quitter` | `mates.chercher` | Rend sa place dans sa recherche en cours ; pour qui l'a lancée, l'annule (journalisé). |
| `/mates clore recherche:` | Qui a lancé la recherche, ou `mates.gerer` | Retire la recherche du tableau. Journalisé. |
| `/mates abonnement activite:` | `mates.chercher` | Active ou coupe l'appel pour une activité. |
| `/mates liste` | `mates.chercher` | Recherches en cours, ses abonnements, joueurs en jeu sans équipe connectée. |
| `/config mates [salon:]` | « Gérer le serveur » | Salon du panneau, des recherches et des appels (sans option : affiche). |

- **Activités** : braquage, virée en ville et revente, raid de base, ouverture de cargo, culture et labo (2 joueurs
  par défaut), jouer ensemble (3 joueurs par défaut, le plafond d'un groupe en jeu).
- **Message de la recherche** : activité, places prises, précision, qui l'a lancée, boutons **Rejoindre**,
  **Quitter** et **Clore** ; il se met à jour à chaque place prise ou rendue.
- **Une recherche à la fois** : on ne lance ni ne rejoint une recherche tant qu'on est dans une autre qui n'est pas
  complète. Un groupe complet libère ses membres.
- **Groupe complet** : le groupe est mentionné dans le salon. Si au moins un de ses membres est déjà en vocal, un
  vocal « 🎮 <activité> » s'ouvre dans la catégorie des vocaux à la demande (`/config vocal categorie:…`) et ceux
  qui sont en vocal y sont déplacés ; sinon, pas de vocal (il serait supprimé vide avant l'arrivée du groupe). Comme
  tout vocal à la demande, il disparaît quand il se vide. Un groupe formé n'accepte plus personne, même si un membre
  quitte le serveur. Le groupe formé reste au tableau 3 h, puis en sort seul.
- **Fin d'office** : une recherche qui ne se remplit pas en **1 h** se clôt seule.
- **Anti-abus** : 3 recherches lancées par heure et par personne au plus (chacune appelle les abonnés).
- **Abonnements** : chaque nouvelle recherche prévient les membres du clan abonnés à son activité (sauf qui y est
  déjà), selon leurs [notifications](#notifications-personnelles) : mention dans le salon (par défaut, 40 mentions
  par message au plus), message privé avec le lien de la recherche, ou rien. Sans salon réglé, la mention devient
  un message privé. Le groupe complet est toujours mentionné dans le salon (sans salon, personne n'est appelé).
- **Joueurs seuls en jeu** : membres vus en jeu (compte Steam lié et visible, comme « Qui est en jeu ») dont aucun
  coéquipier d'une équipe du cycle ne joue, hors recherches en cours. Ils sont montrés, jamais appelés.

## Notifications personnelles

Chaque membre choisit comment le bot le prévient, type par type : **message privé**, **mention** dans le salon du
module, ou **rien**. Sans choix, le défaut du serveur s'applique (fixé par le staff), sinon le défaut d'usine.

| Type (code) | Ce qui déclenche | Mention dans | Défaut d'usine |
|---|---|---|---|
| Alerte raid (`raid`) | [Alerte raid](#alerte-raid) pendant qu'on est en jeu avec le rôle Défense | Salon d'alerte | Message privé |
| Mon équipe se connecte (`equipe_en_jeu`) | Un coéquipier lance le jeu (abonnement `/steam alerte`) | Fil de l'équipe | Message privé |
| Rappels du wipe (`rappel_wipe`) | 24 h et 1 h avant le wipe, en plus de l'annonce du salon | Salon d'annonce du cycle | Rien |
| Rappels d'op (`rappel_op`) | Op où l'on a répondu Présent ou Retard | — | Message privé, **imposé** |
| Minuteur de production (`minuteur`) | Un de ses [minuteurs](#minuteurs-de-production) arrive à échéance | — (message privé) | Message privé |
| Recherche de mates (`mates`) | Un groupe se cherche pour une activité suivie ([Recherche de mates](#recherche-de-mates)) | Salon des recherches | Mention |

| Commande | Pour qui | Contenu |
|---|---|---|
| `/notifications voir` | `notifications.regler` | Ses réglages, type par type, avec leur origine (son choix, défaut du serveur, imposé), et ses heures de silence. |
| `/notifications regler type: facon:` | `notifications.regler` | Message privé, Mention, Rien, ou « Défaut du serveur » pour revenir au défaut. |
| `/notifications silence [debut:] [fin:]` | `notifications.regler` | Heures de silence, heure de Paris (`HH:MM`, la fin est exclue et peut passer minuit : `23:00` → `07:30`). Sans heure : retirées. |
| `/notifications defaut type: facon:` | `notifications.defauts` | Défaut du serveur pour un type ; « Défaut d'usine » le retire. Journalisé. |

- **Heures de silence** : pendant le créneau, rien n'arrive (ni message privé ni mention personnelle), sauf les types
  imposés. Une notification tombée pendant le silence est perdue, pas différée. Les appels **collectifs** d'un rôle
  (rôle Défense de l'alerte raid, rôle mentionné dans l'annonce du wipe) ne sont pas des notifications
  personnelles : ils passent outre ces réglages.
- **Mention sans salon** : si le salon du module n'est pas réglé (ou l'équipe n'a pas de fil), la mention devient
  un message privé.
- **Garde membre** : seuls les membres du clan enregistrent des réglages ; un membre qui quitte le serveur perd les
  siens. Les réglages personnels ne sont pas journalisés, les défauts du serveur le sont.
- **Pour un module** : `notifications::send::deliver(ctx, guild, Kind::…, &destinataires, &notice)` applique les
  réglages de chacun (`notifications::decide`, pur et testé) ; le module ne fait plus ses envois lui-même.

## Sanctions

Avertir un membre, noter un fait à son sujet, lever une sanction. L'historique est réservé au staff
(`sanction.voir`, Leads par défaut) et au **rôle Modo** (`/config sanctions role_modo:@…`), rôle à part qui ouvre les
sanctions à ses porteurs du clan sans rien leur ouvrir d'autre. **Aucune exclusion automatique** : le bot compte les
avertissements actifs, le staff décide.

| Commande | Pour qui | Contenu |
|---|---|---|
| `/sanction avertir membre: motif: [prevenir:]` | `sanction.gerer` ou rôle Modo | Avertit un membre du clan (motif de 1 000 caractères au plus). Le membre reçoit le motif en message privé, sans le nom de l'auteur ; `prevenir:false` ne lui envoie rien. Journalisé. |
| `/sanction noter membre: texte:` | `sanction.gerer` ou rôle Modo | Note un fait sur un membre du clan. Une note n'est jamais montrée au membre. Journalisé. |
| `/sanction lever sanction: [motif:]` | `sanction.gerer` ou rôle Modo | Lève un avertissement ou une note (autocomplétion parmi les sanctions actives, sauf celles qui te visent ; il faut aussi `sanction.voir`). Rien n'est effacé : la sanction reste dans l'historique, marquée levée, avec qui, quand et pourquoi. Journalisé. |
| `/sanction historique membre:` | `sanction.voir` ou rôle Modo | Décompte (avertissements actifs, notes, levées) et les 25 dernières sanctions du membre ; tout l'historique sur le site. |
| `/config sanctions [role_modo:] [sans_modo:]` | « Gérer le serveur » | Rôle Modo, un rôle à part : @everyone, un rôle géré par une intégration et les rôles des rangs sont refusés. `sans_modo:true` le retire (seuls les niveaux comptent alors). |

- **Qui peut être sanctionné** : un membre du clan (rôle Soldat, Lieutenant ou Lead), jamais soi-même. L'auteur doit
  lui aussi faire partie du clan : « Gérer le serveur » sans rang voit l'historique, sans rien enregistrer.
- **Levée** : une seule fois, et jamais par la personne visée (un autre membre du staff s'en charge).
- **Message privé** : si Discord le refuse (messages privés fermés), la réponse le dit et le site l'affiche ; à
  prévenir autrement.
- **Départ du serveur** : les sanctions restent, comme le journal du staff.

## Encyclopédie

Les fiches du jeu et ses calculateurs, propres à chaque serveur. À la première consultation, le bot amorce les seules
données sûres du relevé communautaire du 4 décembre 2026 : les huit braquages dont on connaît butin, temps et
matériel, les clés et outils qu'ils demandent (sans prix : inconnu), et le barème (notoriété, blanchiment,
décodeurs). Aucun troc de Lenny ni aucune carte n'y figure : ces sections partent vides. Une donnée inconnue reste
**vide** plutôt qu'inventée ; le staff la complète sur le [site](site-web.md#encyclopédie) (`encyclopedie.modifier`).
Chaque fiche porte sa **date de vérification** (celle du relevé, puis celle de la dernière correction) et sa source.
Une fiche supprimée ne revient pas.

| Commande | Droit | Effet |
|---|---|---|
| `/encyclopedie braquage cible: [joueurs:]` | `encyclopedie.consulter` | Butin, temps pour tout ouvrir, matériel, rentabilité ($ par minute, part de chacun) ; bouton **Lancer en op**. Si ROB RUN Wiki décrit le même lieu, son matériel s'affiche dessous (« Selon ROB RUN Wiki »). |
| `/encyclopedie wiki cible:` | `encyclopedie.consulter` | Fiche d'une cible de [ROB RUN Wiki](#matériel-selon-rob-run-wiki) : perceuses, mini-perceuses, cartes, clés, clé USB, porte par porte. |
| `/config wiki [salon:] [arreter:]` | « Gérer le serveur » | Salon du panneau permanent du [matériel par braquage](#matériel-selon-rob-run-wiki), réservé au clan (un salon visible de tout le serveur est refusé) ; `arreter:true` retire le panneau. Sans option : le salon réglé, et ce qui empêche d'y publier. Journalisé quand il écrit. |
| `/encyclopedie fiche nom:` | `encyclopedie.consulter` | Fiche d'un objet, d'un troc, d'une clé (avec les braquages qui la demandent) ou d'une carte (lien). |
| `/encyclopedie revente objet: [quantite:] [notoriete:] [cargo:]` | `encyclopedie.consulter` | Prix de revente au niveau de notoriété choisi, et à chaque niveau ; `cargo:true` applique le multiplicateur du cargo. Le site additionne tout un sac. |
| `/encyclopedie prison argent:` | `encyclopedie.consulter` | Années de prison au wipe, avec la règle du [cycle](#cycle) (1 an par 500 000 $, 40 ans au plus), et ce qui manque pour l'année suivante. |
| `/encyclopedie decodeurs defense: [fusibles_1..3:] [decodeurs_1..3:]` | `encyclopedie.consulter` | Défense totale (valeur nue + fusibles) et le moins de décodeurs à poser, parmi ceux qu'on a (vide : sans limite), avec le temps de pose. |
| `/encyclopedie blanchiment montant:` | `encyclopedie.consulter` | Temps de blanchiment au bureau nu. |
| `/encyclopedie rentabilite [joueurs:]` | `encyclopedie.consulter` | Braquages classés par dollars par minute. |

- **Lancer en op** n'apparaît qu'avec `op.creer`. Il ouvre le formulaire de création d'op ([Ops](#ops)), type
  braquage et titre pré-rempli : même droit, même publication et même journal que `/op creer`. Sur le site, le
  formulaire demande titre, jour, heure et serveur de jeu (pas d'effectif).
- **Décodeurs** : un palier laissé vide est sans limite. À nombre égal, le calcul garde les décodeurs les plus forts
  (ils ne s'achètent pas). Au-delà d'une défense de 2 000, le calcul est refusé.
- **Rentabilité** : butin ÷ temps pour tout ouvrir ; le coût du matériel n'est pas déduit (prix inconnus).

### Matériel selon ROB RUN Wiki

Le bot relit **une fois par jour** [ROB RUN Wiki](https://robrunwiki.com/en/robberies/) (pages anglaises) :
l'index des braquages, celui des bâtiments, puis chaque page, une requête toutes les quatre secondes. Il en garde
les seuls faits utiles : pour chaque **braquage** (7 au relevé du 6 décembre 2026 : coffre d'or de la banque,
armurerie de la police, musée, voiture d'exposition, cargo, tuyau du hacker, livraison spéciale) son lieu, son
statut (disponible, données incomplètes, indisponible) et ce qu'il faut pour commencer ; pour chaque **bâtiment à
portes verrouillées** (21 au relevé) chaque porte, l'outil ou la clé qui l'ouvre, ce qu'elle cache (grands
coffres, coffres de dépôt, armoires, ordinateurs à pirater) et ce qu'il faut apporter. Le matériel total d'une
cible compte **un exemplaire par porte** de l'outil ou de la clé qui l'ouvre (deux portes à la même clé : deux
clés ; le wiki ne dit pas si un outil est consommé), plus ce qu'il faut derrière (**mini-perceuses**, une par grand
coffre) ; la **clé USB de piratage** (USB Hacking Tool) se compte en points (points par ordinateur ×
ordinateurs), et s'affiche « points non précisés » quand la page n'en donne pas. Les nombres sont plafonnés à 999
à la lecture. Les prix du wiki ne sont **pas** repris.

Ces données sont les mêmes pour tous les serveurs Discord. Le texte lu sur le wiki est neutralisé avant d'être
enregistré : mise en forme Markdown, mentions (`@everyone`, `<@…>`), liens et caractères invisibles s'affichent
tels quels, sans effet. Seul robrunwiki.com est lu (redirection ailleurs refusée), une page de plus de 2 Mo est
refusée. Une page qui ne se lit plus (réseau, structure du site changée, cible connue revenue sans porte, ligne
d'index illisible) compte comme un échec et garde sa **dernière version valide** : rien n'est effacé sur un échec.
Une cible n'est retirée qu'absente de **deux lectures complètes consécutives**, et jamais quand plus de deux cibles
(ou plus d'un quart) disparaîtraient d'un coup : le bot laisse alors tout en place et le note dans ses journaux.
`/config etat` part de la dernière lecture réussie des deux index, datée de la **fin** du passage (les pages prennent
quelques minutes, rien n'est enregistré avant la dernière ; le calendrier, lui, part du début du passage, sans glisser
d'un jour à l'autre), et signale les pages illisibles du dernier passage
(« 2 page(s) illisible(s) : … ») ; le bot réessaie six heures après un échec.

- **Homonymes** : plusieurs bâtiments portent le même nom dans le même quartier (deux « Convenience Store » à
  Downtown). Le bot leur ajoute un qualificatif : celui que le wiki donne lui-même à leurs clés (« Room Key
  Convenience Store (Downtown North) » → « Convenience Store (Downtown North) » ; une salle comme « (left) », un
  numéro, le nom du quartier ou un texte de plus de 40 caractères ne comptent pas), sinon des mots tirés de
  l'adresse de leur page (« (Est) », « (Pont) », « (Ouest) », « (Jetée) »… ; « Bâtiment » ou « Braquage » seulement
  entre un bâtiment et un braquage du même nom), à défaut un numéro tiré de l'adresse (« n° 2 »). En dernier
  recours, un numéro d'ordre partout (« (n° 1) ») ; l'adresse elle-même n'est jamais montrée dans un menu ni
  l'autocomplétion, seulement à côté, dans la fiche et l'encart (« Shop (n° 1 · `shop_alpha`) »). Partout :
  panneau, menu, autocomplétion, titre de la fiche, encart de l'encyclopédie (avec un bouton « Voir sur ROB RUN
  Wiki (Est · Downtown) » par cible). `/encyclopedie wiki cible:` accepte aussi un nom tapé, sans tenir compte des
  majuscules : le libellé de l'autocomplétion (« Convenience Store (Est) — Downtown »), le nom qualifié, le nom
  seul ou le nom de la page (`city_mini_market_east`). Si ce nom désigne plusieurs cibles (le nom seul, ou
  « Convenience Store (Est) » à Downtown et à Sunny Beach), le bot répond « Plusieurs cibles portent ce nom : »
  avec les libellés de l'autocomplétion, quartier compris, et demande de choisir dans la liste proposée.

- **Crédits** : le panneau, chaque fiche et l'encart portent en petit « Source : ROB RUN Wiki · données de la
  version du jeu 0.7.0 vérifiées le … · traduites, reformatées et totalisées par le bot », « ROB RUN Wiki » lié au
  wiki, et un **lien actif vers la page source** (titre de la fiche, nom de chaque cible du panneau et de l'encart,
  bouton « Voir sur ROB RUN Wiki »). Les noms d'objets gardent leur nom anglais du
  jeu, entre parenthèses après la traduction (« Mini-perceuse (Mini Drill) »). Les pages des bâtiments ne donnant
  pas la version du jeu, c'est celle des pages de braquage qui est indiquée, et les crédits le disent quand aucune
  page de braquage n'est citée (« version du jeu 0.7.0 (indiquée sur les pages des braquages) »).
- **Encyclopédie** : les fiches de braquage restent celles du staff. Si une fiche porte le nom d'une cible du wiki
  (« Looty Bay Bank », « Strip Club »…), `/encyclopedie braquage` ajoute dessous un encadré « Selon ROB RUN Wiki »,
  au même aspect que la fiche du wiki : les crédits juste sous le titre, le matériel de deux cibles au plus (même
  bloc que le panneau ; les autres : `/encyclopedie wiki`) et un bouton par page. La fiche n'est jamais modifiée ;
  trop longue, c'est elle qui est raccourcie, jamais les crédits.

`/config wiki salon:#…` publie le panneau permanent **Matériel par braquage** (Components V2, lisible d'abord sur
téléphone) : un en-tête (légende des icônes montrées, 🔩 perceuse · 🪛 mini-perceuse · 🔑 clé · 🪪 carte · 💾 clé
USB (points) · 🧰 autre objet · 🎒 pour commencer · 🚪 portes, avec dessous en petit les noms du jeu, « carte = ID
Card, Keycard »… ; puis l'heure de la dernière lecture, absente tant que rien n'est lu), un encadré **Braquages et
événements** (statut, ce qu'il faut pour commencer, lieu), puis les **bâtiments par quartier** (Downtown, Sunny
Beach…), ceux qui demandent une perceuse d'abord. Chaque cible est un bloc court : son nom lié à sa page, puis son
matériel sur une ligne (« 🔩 **1** 🪛 **5** 🔑 1 💾 2 🚪 2 », perceuses en gras ; trop longue, la clé USB et les portes
passent dessous en petit). Dessous, les deux menus, puis les crédits. Un ancien panneau en embeds est converti à sa
prochaine mise à jour (republié, l'ancien message supprimé, si Discord refuse la conversion) : tant qu'il n'est pas
su en Components V2, le bot doit aussi pouvoir « Envoyer des messages » dans le salon, et `/config etat` le signale.
La fiche d'une cible (menus, `/encyclopedie wiki`) suit le même aspect : titre lié à la page, « À apporter »
(perceuses d'abord), « Portes », crédits et bouton « Voir sur ROB RUN Wiki ». Le panneau est édité en place **dès la
fin** d'une lecture qui change les données (et après la première lecture réussie), vérifié toutes les 30 minutes et
republié dans les six heures s'il a été supprimé. Le message est limité à 4000 caractères : les cibles montrées sont
choisies d'abord, **les braquages et événements, puis les bâtiments qui demandent le plus de perceuses (puis de
mini-perceuses), tous quartiers confondus** ; elles sont ensuite rangées par quartier. Ce qui ne tient pas est
annoncé après un séparateur, sous les encadrés (« … et N autre(s) : `/encyclopedie wiki` »). `/config wiki
arreter:true` le retire.

- **Visibilité** : comme le panneau des classements, il est visible de tous ceux qui voient le salon, sans passer
  par `encyclopedie.consulter` : `/config wiki` refuse un salon que @everyone peut voir, et avertit si
  `encyclopedie.consulter` est réglé au-dessus des Soldats. Les droits du bot (« Voir le salon », « Envoyer des
  messages », « Intégrer des liens ») sont vérifiés avant d'enregistrer le salon, puis suivis dans `/config etat`.
- Aucune mention ne notifie qui que ce soit. `/config wiki` journalise ce qu'il écrit (salon réglé, panneau
  retiré) ; un affichage ou un refus ne va pas au journal.

| Menu | Pour qui | Effet |
|---|---|---|
| Détail d'un bâtiment · Détail d'un braquage ou événement | `encyclopedie.consulter` | Deux menus, un par sorte de cible : la fiche complète de la cible, visible de soi seul, avec le bouton « Voir sur ROB RUN Wiki ». 25 cibles au plus par menu (bâtiments par perceuses, braquages dans l'ordre du wiki) ; au-delà, le menu l'annonce (« 25 sur 40, les autres : /encyclopedie wiki »). |

## Bons plans

Les astuces du clan, proposées par les membres et relues par le staff avant d'être visibles de tous.
`/config bonsplans salon:#…` règle le salon du panneau : les cinq bons plans les plus utiles, le nombre de
propositions en attente, et les boutons **Proposer** (formulaire), **Parcourir** (par catégorie) et **À relire**
(staff).

| Commande | Pour qui | Contenu |
|---|---|---|
| `/bonplan proposer titre: categorie: texte: [lien:]` | `bonplan.proposer` | Propose un bon plan : titre (3 à 80 caractères), catégorie, texte (10 à 1000), lien `https://` facultatif vers une capture ou une source. Cinq propositions en attente au plus par membre. |
| `/bonplan liste [categorie:]` | `bonplan.proposer` | Bons plans validés, les plus utiles d'abord, avec un menu pour changer de catégorie et ouvrir chacun. |
| `/bonplan voir bonplan:` | `bonplan.proposer` | Ouvre un bon plan, avec ses boutons (voter, relire, retirer selon les droits). |
| `/bonplan voter bonplan:` | `bonplan.proposer` | Vote 👍 pour un bon plan validé, ou retire son vote. Pas pour le sien. |
| `/bonplan mes` | `bonplan.proposer` | Ses propositions et leur statut (en attente, validé, refusé avec le motif, retiré). |
| `/bonplan attente` | `bonplan.valider` | Propositions à relire, la plus ancienne d'abord. |
| `/bonplan valider bonplan:` · `/bonplan refuser bonplan: [motif:]` | `bonplan.valider` | Valide ou refuse une proposition (motif de 200 caractères, montré à l'auteur). Personne ne relit ses propres propositions. Journalisé. |
| `/bonplan retirer bonplan:` | L'auteur (en attente) ou `bonplan.valider` (validé) | L'auteur supprime sa proposition encore en attente ; le staff retire un bon plan validé, qui reste visible de son auteur, marqué retiré. Le retrait par le staff est journalisé. |
| `/config bonsplans [salon:]` | « Gérer le serveur » | Salon du panneau. |

- **Catégories** : Argent et revente, Braquages, Base et construction, Combat et raids, Astuces diverses.
- **Classement** : par votes 👍, puis du plus récemment validé au plus ancien.
- **Visibilité** : un bon plan en attente ou refusé n'est visible que de son auteur et du staff.
- Un membre qui quitte le serveur perd ses votes ; ses bons plans restent. Une proposition dont l'auteur n'est
  plus du clan ne peut plus être validée (rien n'est publié en son nom) : le staff la refuse.

## Annonces

Les annonces Steam du jeu (patch notes) publiées dans un salon du serveur, au rendu propre, avec un résumé facultatif
rédigé par un Lead. `/config annonces salon:#annonces` règle le salon ; le bot relève ensuite Steam toutes les
**15 minutes** (API publique, sans clé : rien à configurer côté Steam).

| Commande | Pour qui | Contenu |
|---|---|---|
| `/annonces liste` | `annonces.voir` | Les dix dernières annonces, avec le lien vers leur message (📝 : résumée). |
| `/annonces resume annonce:` | `annonces.gerer` (membre du clan) | Ouvre un formulaire prérempli : rédige, corrige ou retire (champ vide) le résumé. Le message de l'annonce se met à jour. Journalisé. |
| `/annonces verifier` | `annonces.gerer` | Relève Steam tout de suite et publie les nouvelles annonces. |
| `/config annonces [salon:] [arreter:]` | « Gérer le serveur » | Salon de publication (texte ou annonces) ; `arreter:true` arrête la publication, l'historique reste. |
| `/annonces publier salon: [couleur:] [image:] [mention:] [role:]` | `annonces.publier` (membre du clan) | Ouvre un formulaire titre + texte, puis publie l'annonce au nom du bot dans le salon choisi. Voir [Annonce libre du staff](#annonce-libre-du-staff). Journalisé. |

- **Message** : titre (lien vers Steam), date et auteur, le résumé du staff en tête (« 📝 En bref »), puis la patch
  note convertie du BBCode de Steam (titres, gras, listes, liens) et sa première image. Une patch note trop longue
  est coupée proprement, avec un lien « Lire la suite sur Steam ». Les annonces sont en anglais : **aucun résumé ni
  traduction automatique**.
- **Sans doublon** : chaque annonce Steam n'entre qu'une fois par serveur, même si deux relevés se croisent ou si
  Steam la renvoie à chaque passage.
- **Au réglage du salon**, seules les annonces des dernières 24 h sont publiées ; les plus anciennes vont
  directement à l'historique du site, sans message. Changer de salon ne republie rien. Une annonce de plus de
  7 jours n'est jamais publiée (bot arrêté longtemps, par exemple).
- Si Discord refuse le message (droits du salon), l'annonce reste en attente et est retentée aux relevés suivants
  (quand Steam répond), pendant 7 jours ; au-delà, elle passe à l'historique sans message.

### Annonce libre du staff

`/annonces publier salon:#…` (droit `annonces.publier`, Leads par défaut, et rôle membre du clan) publie un message
du staff **au nom du bot** : un embed avec un titre et un texte, saisis dans un formulaire.

- **Formulaire** : titre (256 caractères), texte en Markdown Discord (4000 caractères, la limite des formulaires
  Discord), image (prérempli avec `image:`). Un émoji ou une lettre accentuée compte pour plusieurs caractères dans
  la limite totale de l'embed : un texte très chargé en émojis peut être refusé, raccourcis-le.
- **Couleur** (`couleur:`) : bleu (par défaut), vert, jaune, orange, rouge, violet, rose, gris (proposées pendant la
  saisie), ou un code hexadécimal `#RRGGBB`.
- **Image** (`image:`) : une adresse `https://…`, affichée sous le texte.
- **Mention** : **personne n'est pinguée par défaut**, même si le texte contient « @everyone » ou un rôle.
  `mention:@here` / `mention:@everyone`, ou `role:@…`, ajoute la mention au-dessus de l'embed et ne pingue qu'elle.
  **Toi comme le bot** devez avoir « Mentionner @everyone, @here et tous les rôles » dans le salon (sauf pour un
  rôle mentionnable) : le bot ne pingue jamais à ta place ce que tu ne pourrais pas pinguer toi-même. Sinon, la
  commande le dit avant d'ouvrir le formulaire.
- **Salon** : texte ou annonces, **que tu vois**, où le bot a « Voir le salon », « Envoyer des messages » et
  « Intégrer des liens » (toi, tu n'as pas besoin d'y écrire). Un salon que tu ne vois pas est refusé comme
  introuvable. Sinon, la commande dit quelle permission donner au bot. Tout est revérifié à l'envoi du formulaire.
  Si la publication échoue après le formulaire, le bot te renvoie ton texte pour que tu ne le perdes pas ; une fois
  le message publié, l'annonce compte comme publiée (journal compris), même si son historique n'a pas pu être gardé.
- **Journal** : titre, salon et mention, avec l'auteur. L'annonce rejoint l'historique « Annonces du staff » du site.
- Même formulaire sur le site (page Annonces), mêmes règles, même journal.

## Stats et classements

Classements du clan **par cycle** et **de tous les temps**, calculés à partir de ce que le bot sait déjà. Seuls les
**membres actuels du clan** (rôle membre, lieutenant ou lead) apparaissent ; les données d'un membre qui quitte le
serveur sont effacées avec le reste ([départ du serveur](#steam)). Perdre le rang sans quitter le serveur retire
des classements sans rien effacer.

| Catégorie | Ce qui compte |
|---|---|
| Temps de jeu | Sessions de jeu (compte Steam lié) dans la période. |
| Assiduité aux ops | Ops closes de la période (hors annulées) où le membre a répondu **Présent** ou **Retard**. |
| Défenses rejointes | « J'arrive » sur les alertes raid de la période, **fausses alertes exclues**. |
| Temps de réponse | **Médiane** des délais entre le lancement de l'alerte et « J'arrive » ; à partir de **2 défenses**. Le plus rapide en tête. |
| Années de prison | Années déclarées pour le cycle (0 à 40, le maximum d'un wipe) ; leur somme pour tous les temps. |
| Temps total Steam | Dernier relevé quotidien du temps de jeu du compte Steam ([Steam](#steam)), **le même quelle que soit la période**. Ni détails de jeu privés, ni compte masqué. Pas de distinction de fin de cycle. |

Les ex æquo partagent leur rang (1, 1, 3). Les **résultats du clan** accompagnent chaque classement : ops réussies ou
échouées, raids repoussés, bases raidées, fausses alertes. Un cycle court de son ouverture à son wipe (ou à sa
clôture par le staff).

| Commande | Pour qui | Contenu |
|---|---|---|
| `/stats classement [categorie:] [periode:]` | `stats.voir` | Les dix premiers d'une catégorie (temps de jeu par défaut), sa propre place, les résultats du clan. Période : cycle en cours (sinon le dernier clos) ou tous les temps ; le temps total Steam est toujours de tous les temps, résultats du clan compris. |
| `/stats fiche [membre:]` | `stats.voir` | Chiffres d'un membre du clan sur le cycle et de tous les temps (temps total Steam avec ceux de tous les temps ; sur sa propre fiche, même si son compte est masqué). |
| `/stats prison annees: [membre:] [cycle:]` | `stats.declarer` (membre du clan) ; `membre:` : `stats.gerer` | Déclare ses années de prison d'un cycle en cours ou clos depuis moins de **48 h** ; 0 efface. S'il y en a plusieurs (le cycle vient de finir et le suivant est ouvert), `cycle:` dit lequel. Le staff corrige la déclaration d'un membre, même hors délai. Journalisé. |
| `/config stats [salon:] [arreter:]` | « Gérer le serveur » | Salon du panneau permanent des classements, réservé au clan (un salon visible de tout le serveur est refusé) ; `arreter:true` retire le panneau. Sans option : le salon réglé, et ce qui empêche d'y publier. Journalisé quand il écrit. |

- **Distinctions de fin de cycle** : le premier de chaque catégorie (ex æquo compris) reçoit une distinction —
  ⏱️ Pilier du serveur, 📋 Toujours présent, 🛡️ Rempart, ⚡ Éclair, ⛓️ Taulard. Elles paraissent dans le **bilan du
  wipe** (module Cycle), calculées à ce moment-là. La page Classements du site les recalcule à chaque visite (clan
  actuel, déclarations faites pendant les 48 h) : provisoires tant que le cycle est en cours, elles peuvent ensuite
  différer du bilan publié.
- Les années de prison se déclarent aussi sur le site ; même règle, même journal.

### Panneau des classements

`/config stats salon:#…` publie un panneau permanent dans le salon (Components V2) : le **podium de chaque
catégorie** sur le cycle en cours (sinon le dernier clos, marqué « clos » ; le temps total Steam reste de tous les
temps), les **résultats du clan** et, une fois un cycle clos, le **rappel de ses distinctions** (celles du bilan du
wipe, recalculées sur le clan actuel ; au-delà de trois ex æquo : « … et 12 autres »). Le podium garde tous les
ex æquo des trois premiers rangs, quatre lignes au plus (« … et N ex æquo »). Les noms s'affichent sans notifier
personne ; seuls les membres actuels du clan apparaissent, les comptes Steam masqués restent masqués.

- **Visibilité** : le panneau est **visible de tous ceux qui voient le salon**, sans passer par `stats.voir`.
  `/config stats` refuse donc un salon que @everyone peut voir (« Ce salon est visible de tout le serveur : choisis
  un salon réservé au clan. »). Si `stats.voir` est réglé au-dessus des Soldats, la commande avertit seulement : le
  panneau reste visible des membres qui voient le salon. Un salon devenu visible de tous est signalé comme problème
  bloquant dans `/config etat`, le panneau déjà publié y est retiré et plus rien n'y est publié.
- **Droits du bot** : avant d'enregistrer le salon, le bot vérifie qu'il y a « Voir le salon », « Envoyer des
  messages » et « Intégrer des liens » (pour mettre à jour un panneau déjà publié, Discord ne demande pas
  « Envoyer des messages ») ; sinon la réponse nomme les droits manquants et rien n'est enregistré. Un refus de
  Discord à la première publication est expliqué de la même façon. Retiré plus tard, un droit apparaît comme
  problème bloquant dans `/config etat` (et sur la page Configuration du site).
- **Mise à jour**, en tâche de fond : après une op close, une alerte raid close, une déclaration d'années de prison
  (Discord ou site), l'ouverture ou la clôture d'un cycle et un **départ du serveur** (immédiat) ; toutes les
  10 minutes pour le temps de jeu et les rôles (un membre qui **perd le rôle** du clan sans quitter le serveur sort
  du panneau au passage suivant, 10 minutes au plus). Le panneau n'est réédité que si son contenu change ; supprimé
  à la main, il est republié dans l'heure. Au redémarrage du bot, il est réédité (ou republié) au premier passage
  où les membres du serveur sont chargés. Au wipe, il passe au nouveau cycle et rappelle les distinctions de celui
  qui vient de finir.
- `/config stats` journalise ce qu'il écrit (salon réglé, panneau retiré) ; un affichage ou un refus ne va pas au
  journal.

| Bouton | Pour qui | Effet |
|---|---|---|
| 📜 Tous les temps | `stats.voir` | Les mêmes classements de tous les temps, en réponse visible de soi seul ; « Cycle en cours » (ou « Dernier cycle » si aucun n'est ouvert) y revient. Le panneau public reste sur le cycle. |
| 📊 Ma fiche | `stats.voir` | Comme `/stats fiche`, en réponse visible de soi seul (hors du clan : « Tu n'es pas dans le clan : pas de fiche. »). |
| ⛓️ Déclarer mes années de prison | `stats.declarer` (membre du clan) | Formulaire prérempli avec sa déclaration, pour le cycle à déclarer ; mêmes règles et même journal que `/stats prison` (cycle du serveur et délai revérifiés à l'envoi). S'il y a plusieurs cycles à déclarer, il renvoie vers `/stats prison cycle:`. |
| 🌐 Ouvrir sur le site | — | Page Classements (si le site est configuré). |

## Écran de guerre

Une page du site à laisser ouverte sur un second moniteur pendant une op ([Site web → Écran de
guerre](site-web.md#écran-de-guerre)) : op en cours, phase et compte à rebours en grands chiffres, présents par trio,
places manquantes, alertes raid ouvertes et qui est en jeu. Elle se met à jour toute seule et ne défile pas.

Elle s'ouvre depuis le bouton 🖥️ **Écran de guerre** du message de chaque op ouverte sur Discord, ou depuis la page
Ops du site. Aucune commande, aucun réglage, aucune écriture : rien n'est journalisé.

Pas de permission propre : l'écran demande `op.repondre` (comme la page Ops), et chaque encadré suit le droit de la
page d'où viennent ses données. Sans `raid.alerter`, pas d'encadré des alertes ; sans `steam.voir` ou hors du clan,
pas d'encadré « En jeu ». Les comptes Steam masqués restent masqués comme sur la page En direct.

## Vocaux à la demande

`/config vocal entree:… categorie:…` : rejoindre le salon d'entrée crée un vocal dans la catégorie (un par personne : qui en a déjà un y retourne) et y déplace le
membre ; le vocal est supprimé dès qu'il se vide (et au redémarrage du bot s'il est resté vide). Il faut le droit
`vocal.creer` (membres par défaut) et un compte Steam lié ; sinon le membre est sorti du salon d'entrée et reçoit
l'explication en message privé.

## Candidatures

Les candidatures passent par les [tickets](tickets.md#candidatures) : un ticket ouvert par une personne présente sur
le serveur sans rang porte « Accepter la candidature » et « Refuser » (`ticket.candidature`). Accepter pose le rôle
Soldat et lance l'accueil Steam ; refuser note la décision. Les deux sont journalisés.

## Page publique

Vitrine facultative du clan sur le site, lisible **sans connexion** à l'adresse `/clan/<serveur>`. Elle est
**désactivée** par défaut : tant qu'elle l'est, l'adresse répond « page introuvable », exactement comme pour un
serveur inconnu.

Un admin (`site.page_publique`, « Gérer le serveur » par défaut, et membre du clan) l'active et la rédige depuis le
site, page **Page publique** des réglages ([Site web](site-web.md#page-publique)) :

- **nom** (60 caractères ; vide : nom du serveur Discord) et **logo** (image hébergée par Discord ; vide : icône du
  serveur) ;
- **texte** de présentation (2 000 caractères, texte brut, paragraphes séparés par une ligne vide) ;
- **effectif** : le nombre de personnes qui ont un rang (Soldat, Lieutenant ou Lead), affichable ou non, jamais
  leurs noms ;
- bouton **« Postuler »** : une invitation Discord (`https://discord.gg/…`). Le candidat rejoint le serveur et écrit
  au bot en message privé : le ticket ouvert porte les boutons de [candidature](#candidatures).

Chaque enregistrement est journalisé (« 🌐 Page publique modifiée »). La page ne montre **aucune donnée sensible** :
ni bases, ni cibles, ni notes, ni serveur de jeu du cycle, ni identifiant de membre (un test de l'API le vérifie).

## Accueil

Un message de **bienvenue** à chaque arrivée sur le serveur et un message de **départ** à chaque départ. Il concerne
**tout le monde**, clan ou non : aucun rang n'est demandé à l'arrivant, et rien n'est enregistré à son nom. Les
bots ne sont ni accueillis ni salués au départ. Il faut l'intent **Server Members** ([Discord](discord.md)).

```
/config accueil salon:#bienvenue reglement:#règlement general:#général
/config accueil texte:Présente-toi dans #général, on t'attend !
```

| Commande | Pour qui | Contenu |
|---|---|---|
| `/config accueil [salon:] [texte:] [image:] [reglement:] [candidatures:] [general:] [salon_depart:] [depart:] [retirer:]` | `accueil.regler` (« Gérer le serveur » par défaut) | Sans option, affiche les réglages. Chaque option change un seul réglage : `depart:false` coupe les messages de départ, `depart:true` les rétablit ; `retirer:` efface un réglage (`texte` revient au texte par défaut, `bienvenue` arrête les messages de bienvenue — **et les départs**, si `salon_depart` n'est pas réglé). Journalisé. |

- **Message de bienvenue** (salon `salon:`) : titre « 👋 Bienvenue *pseudo* ! », mention de l'arrivant (la seule
  qui pingue), nom du serveur, **texte d'introduction** (1 000 caractères, sur une ligne avec `texte:`, en
  plusieurs paragraphes depuis le site ; par défaut un texte neutre : « Ravi de te voir parmi nous ! … »), liens
  vers les salons du règlement, des candidatures et de discussion s'ils sont réglés, « Tu es le *N*e membre 🎉 »,
  avatar en vignette, image en grand si réglée (lien `https://` avec un hôte), et en pied « *serveur* · Membre
  n°*N* · date et heure (Paris) ». *N* est le nombre de membres du serveur que le bot connaît, lu dès que l'arrivée
  est enregistrée (arrivant compris) ; sans ce nombre (serveur pas encore chargé), la ligne est omise.
- **Message de départ** : « 👋 **pseudo** a quitté le serveur. », sans mention ni aperçu de lien, dans
  `salon_depart:` ou, à défaut, le salon de bienvenue. Le pseudo est cité tel quel : mise en forme, `@everyone`,
  `<@…>` et caractères invisibles sont neutralisés. Il paraît aussi pour une personne **exclue ou bannie** (Discord
  ne distingue pas ces départs). Actif par défaut. L'effacement des données du partant ([Steam](#steam)) n'en dépend
  pas.
- **Vague d'arrivées ou de départs** (raid de comptes, purge) : au plus **5 messages par 30 secondes** par serveur
  et par sens ; au-delà, plus de message à l'unité, et le journal du bot note combien ont été retenus.
- **Qui règle** : `/config` n'apparaît sur Discord qu'aux membres ayant « Gérer le serveur » ; abaisser le niveau
  de `accueil.regler` ouvre la section Accueil de la page Configuration du site, pas la commande (à moins d'en
  changer la visibilité dans *Paramètres du serveur → Intégrations*). `/aide` suit la même règle. Il n'y a **pas de
  garde membre** pour régler l'accueil : comme les autres `/config`, aucun auteur n'est stocké avec les réglages,
  seul le journal du staff nomme qui les a changés.
- Le **site** offre les mêmes réglages dans la page Configuration, avec l'aperçu des deux messages
  ([Site web](site-web.md#configuration)).
- Le [module ticket](tickets.md) peut aussi envoyer un **message privé d'accueil** (`enableGreeting`) : les deux
  coexistent, l'un en privé, l'autre dans le salon.
- **Droits du bot** : dans le salon de bienvenue, « Voir le salon », « Envoyer des messages » et « Intégrer des
  liens » ; dans le salon des départs, « Voir le salon » et « Envoyer des messages ». Attention aux catégories qui
  refusent l'écriture à @everyone : le rôle du bot y a besoin de son exception. `/config accueil` (réglage ou simple
  affichage) et la section Accueil du site disent quel droit manque dans quel salon, sans refuser les réglages ;
  `/config etat` le signale comme problème bloquant.
- Si Discord refuse le message (salon supprimé, droits retirés), rien n'est envoyé et l'erreur est notée dans le
  journal du bot ; `/config etat` signale un salon réglé puis supprimé.

## Panneaux d'information

Trois panneaux permanents, publiés et tenus à jour par le bot (un message édité à chaque changement, republié s'il
a disparu), chacun dans son salon :

```
/config infos reglement:#règlement aide:#aide recrutement:#recrutement
/config infos role_acceptation:@Règlement-accepté     ← facultatif
/config infos sans_role:true                          ← « J'accepte » ne pose plus de rôle
```

| Panneau | Contenu | Bouton |
|---|---|---|
| **Règlement** | Titre, texte, image, pied de page (par défaut « En restant sur le serveur, tu acceptes ce règlement. ») | « J'accepte » |
| **🎫 Besoin d'aide ?** | Invite à écrire au bot en message privé : un [ticket](tickets.md) s'ouvre | Lien « Ouvrir un ticket » vers la conversation privée avec le bot |
| **Recrutement** | « 📝 Le clan recrute ! » et les consignes (par défaut : pseudo et Steam, âge, temps de jeu, disponibilités) ; fermé : « 🔒 Recrutement fermé », sans bouton | Lien « Candidater (MP au bot) » |

**« J'accepte »** (cliquable par toute personne du serveur, voir [Permissions](#permissions)) répond en privé. Si
un admin a réglé un **rôle d'acceptation**, le bot le pose (sauf si la personne l'a déjà) ; il faut pour cela que le
rôle du bot soit placé au-dessus de lui avec « Gérer les rôles », sinon la réponse le dit et invite à prévenir un
admin. Pour un **membre du clan**, la date de la première acceptation est notée : `/infos acceptations` (ou la page
du site) liste les dernières, et l'acceptation est effacée au départ de la personne. Hors du clan, rien n'est noté :
la réponse remercie sans dire le contraire. Pas de réaction ✅ : tout passe par le bouton.

Le bouton étant public, le **rôle d'acceptation** doit rester anodin. `/config infos` refuse @everyone, un rôle géré
par une intégration, le rôle membre, Lieutenant, Lead ou Modo (le bouton contournerait la candidature) et tout rôle
qui donne Administrateur, Gérer le serveur, les rôles, les salons, les webhooks, les messages ou les pseudos,
Expulser, Bannir, Exclure temporairement, Mentionner @everyone ou Voir les logs du serveur. La vérification est
refaite à chaque clic : un rôle devenu dangereux n'est plus posé, la réponse invite à prévenir un admin, et
`/config etat` signale le problème. Changer le salon d'un panneau supprime l'ancien message.

**Textes modifiables sans redéploiement**, droit `infos.regler` (« Gérer le serveur » par défaut, et membre du clan) :

| Commande | Effet |
|---|---|
| `/infos modifier panneau:` | Formulaire prérempli : titre (200 caractères), texte (4 000, Markdown Discord), image (lien https), pied de page (règlement) ou état ouvert / fermé (recrutement). Un champ vidé reprend le texte par défaut. |
| `/infos recrutement etat:` | Ouvre ou ferme le recrutement. |
| `/infos acceptations` | Nombre d'acceptations du règlement et les 25 plus récentes (mentions sans notification). |
| `/infos publier` | Republie les trois panneaux dans leurs salons. |

Les mêmes textes se rédigent sur le site, page **Panneaux d'information** des réglages
([Site web](site-web.md#panneaux-dinformation)). Chaque modification est journalisée (« 📌 Panneau d'information
modifié »), le panneau suit aussitôt sur Discord. Les panneaux sont des embeds : un texte trop long pour Discord est
tronqué (« … »), jamais refusé. Ils ne mentionnent ni ne notifient personne.

**Droits du bot** dans le salon de chaque panneau : « Voir le salon », « Envoyer des messages » et « Intégrer des
liens » pour le publier ; une fois publié, le panneau est édité, ce qui ne demande plus que « Voir le salon » et
« Intégrer des liens » (Discord tranche le reste, un refus est remonté). Une catégorie qui refuse l'écriture à
@everyone (cas courant pour #règlement) la refuse aussi au bot, sauf exception pour son rôle. Avant d'écrire, le bot
vérifie ces droits ; s'il en manque un, rien n'est envoyé et `/config infos`, `/infos modifier`,
`/infos recrutement`, `/infos publier` et le site le disent au lieu d'un ✅ (« Je ne peux pas publier le panneau
Règlement dans #règlement : il me manque « Envoyer des messages ». Donne ce droit à mon rôle dans le salon ou sa
catégorie. », ou « Je ne peux pas mettre à jour… » pour un panneau déjà publié). Un refus de Discord malgré ces
droits (droit retiré, salon supprimé, contenu refusé) est remonté de la même façon. Le texte est enregistré quand
même : `/infos publier` le publie une fois le droit donné. `/config etat` signale le salon comme problème bloquant
(« Panneau non publié » ou « Panneau pas à jour », avec le droit manquant).

Le bouton « Ouvrir un ticket » est un lien vers le profil du bot (`https://discord.com/users/<application>`) : le
module ticket ne s'ouvre qu'à partir d'un message privé (c'est ce message qui démarre le ticket), il n'y a donc pas
de bouton qui ouvre un ticket vide. Sans module ticket configuré, `/config etat` le signale. Le recrutement n'est pas
relié aux [candidatures](#candidatures) : celles-ci se décident dans le ticket, qui n'a pas de notion d'ouverture ou
de fermeture.

## Journal du staff

Les actions sensibles sont enregistrées : configuration modifiée (`/config`, assistant d'installation), compte Steam
lié ou délié pour un autre membre, cycle ouvert, modifié ou clos, équipe modifiée, supprimée, reconduite ou complétée
par le staff, candidature acceptée ou refusée, op créée, close ou annulée, base de raid déclarée, alerte raid lancée ou close, cible de raid repérée, corrigée, changée de statut, convertie en op ou exportée, recherche de mates lancée ou close, notification par défaut changée, avertissement, note ou levée d'une sanction, fiche de l'encyclopédie ajoutée, corrigée ou supprimée, barème de l'encyclopédie corrigé, bon plan validé, refusé ou retiré, résumé d'annonce rédigé ou retiré, années de prison déclarées, page publique modifiée, panneau d'information modifié, annonce du staff publiée, réglages de l'accueil (bienvenue et départ). Même journal pour les gestes faits depuis Discord et depuis le site.
Minuteurs : durée de référence modifiée (`/minuteur reglage`, page Minuteurs).

- Sur le site : `/serveurs/<serveur>/journal`, filtrable par action (`site.journal`, « Gérer le serveur » par
  défaut).
- Sur Discord, en option : `/config journal salon:#journal-staff` publie chaque action dans ce salon
  (mentions affichées, jamais notifiées). `/config journal desactiver:true` arrête la publication.

## Actions au clic droit

Avec le [module ticket](tickets.md), clic droit sur un membre ou un message → **Applications** :

| Action | Sur | Effet | Visible par défaut |
|---|---|---|---|
| Ouvrir un ticket | Membre | Ouvre un ticket avec lui (comme `!newthread`) | Staff des tickets (ses rôles sur le serveur des tickets), d'où que vienne le clic |
| Signaler au staff | Message | Transmet le message (texte, auteur, lien) dans le ticket de la personne qui signale, ouvert au besoin | Tout le monde |

## Assistant d'installation

`/config installer` (« Gérer le serveur ») propose, en privé, tout ce dont le clan a besoin :

| Élément | Nom proposé | Ce qu'il règle |
|---|---|---|
| Rôles | Soldat, Lieutenant, Lead | Rôles des rangs (`/config permission`) |
| Catégorie | ROB RUN | Range les salons des panneaux |
| Salons | `serveur-du-clan`, `annonces-wipe` | Panneau « Serveur du clan », rappels du wipe et bilan (`/config cycle`) |
| Salons | `qui-est-en-jeu`, `lier-steam` | Panneaux Steam (`/config steam`) |
| Salon | `equipes` | Panneau des équipes et fils d'équipe (`/config equipes`) |
| Catégories | Vocaux d'équipe, Vocaux | Vocaux privés des équipes, vocaux à la demande |
| Vocal | ➕ Créer un vocal | Salon d'entrée des vocaux à la demande (`/config vocal`) |

Ce qui est déjà réglé, ou qui existe déjà sous le même nom, est **rattaché** au lieu d'être recréé. Le premier menu
décoche ce qu'on ne veut pas ; le second rattache un élément à un rôle ou salon existant de son choix. Rien n'est
créé avant **Installer** : le bot crée alors ce qui manque, enregistre les réglages, publie les panneaux et note
l'installation au journal du staff. Il lui faut « Gérer les rôles » et « Gérer les salons ».

## État de la configuration

`/config etat` (« Gérer le serveur ») fait le point, en privé, sur chaque module : ✅ prêt, ⚠️ incomplet,
⚪ non utilisé. Pour chaque contrôle, le bot indique ce qui manque et la commande pour le corriger, par
exemple :

| Module | Contrôles |
|---|---|
| Journal du staff | Salon du journal |
| Permissions | Rôles Soldat (membre), Lieutenant et Lead |
| Cycle | Panneau « Serveur du clan », salon des rappels du wipe et du bilan, rôle mentionné (facultatif) |
| Steam | Clé d'API Steam, connexion Steam du site (`WEB_URL`, `DISCORD_CLIENT_SECRET`), panneaux « Qui est en jeu » et « Lier ton compte Steam », accueil en message privé |
| Équipes | Panneau des équipes, catégorie des vocaux d'équipe, salon des fils (facultatifs) |
| Vocaux à la demande | Salon d'entrée, catégorie des vocaux |
| Ops | Salon des ops, catégorie des vocaux d'op (facultative) |
| Alerte raid | Salon d'alerte, rôle Défense, catégorie des vocaux de défense (facultative) |
| Cibles de raid | Forum des fiches de cibles |
| Minuteurs | Salon du tableau du clan (facultatif) |
| Recherche de mates | Salon des recherches, catégorie des vocaux à la demande pour les vocaux de groupe (facultative) |
| Bons plans | Salon du panneau |
| Annonces | Salon des annonces |
| Accueil | Salon de bienvenue, salons cités (règlement, candidatures, discussion) et salon des départs (facultatifs) |
| Panneaux d'information | Salon de chaque panneau, rôle d'acceptation du règlement (facultatif, mais bloquant s'il n'est plus sûr), module ticket si l'aide ou le recrutement est publié (facultatifs) |
| Stats et classements | Salon du panneau des classements (facultatif, mais bloquant si le bot n'y a plus « Voir le salon », « Envoyer des messages » ou « Intégrer des liens », ou si le salon est devenu visible de tout le serveur) |
| ROB RUN Wiki | Lecture du wiki (« Wiki : dernière lecture réussie le … » des deux index, pages illisibles du dernier passage en avertissement ; bloquant seulement si un panneau est réglé et que les index ne se lisent plus depuis trois jours, rien à régler : le bot réessaie seul), salon du panneau du matériel (facultatif, bloquant comme celui des classements) |
| Tickets | Serveur relié au module, salon des logs (si le module est configuré) |

Un salon ou un rôle réglé puis supprimé est signalé. Les réglages facultatifs (▫️) n'empêchent pas un
module d'être prêt. Le site affiche le même état aux administrateurs.
