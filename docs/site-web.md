# Site web

Le bot sert sur le port **8890** une interface React (dossier [`ui/`](../ui/README.md)) et l'API JSON qu'elle
utilise (`/api`, [spécification OpenAPI](#api)). Il démarre toujours, même sans module ticket, ne serait-ce que
pour `/healthz`. Thème clair ou sombre (selon le système ou au choix), adapté au mobile et
[installable sur téléphone](#installation-sur-téléphone), avec une [palette de recherche](#palette-de-commandes) et
une [mise à jour en direct](#mise-à-jour-en-direct).

| Page | Contenu | Accès |
|---|---|---|
| `/` | Accueil : pages ouvertes au compte connecté, par serveur | Tout le monde |
| `/serveurs/<serveur>` | [En direct](#en-direct) : qui est en jeu, cycles en cours, trios en jeu | `steam.voir` (Soldats par défaut) |
| `/serveurs/<serveur>/cycles` | [Cycles](#cycles) : cycles en cours, objectifs, vote du prochain serveur, archive | Membres du clan (gérer : `cycle.gerer`, objectifs : `cycle.objectifs`, voter : `cycle.voter`) |
| `/serveurs/<serveur>/cycles/<cycle>` | [Bilan d'un cycle](#cycles) : objectifs, équipes, temps de jeu | Membres du clan |
| `/serveurs/<serveur>/equipes` | [Équipes](#équipes) et réserve d'un cycle | Membres du clan (s'inscrire : `equipe.rejoindre`, tout gérer : `equipe.gerer`) |
| `/serveurs/<serveur>/ops` | [Ops](#ops) : ops à venir, réponses, absences, assiduité, agenda | `op.repondre` (Soldats par défaut ; créer, clore : `op.creer` ; assiduité : `op.assiduite`) |
| `/serveurs/<serveur>/raid` | [Alerte raid](#alerte-raid) : alertes en cours, bases du cycle, historique, rôle Défense | `raid.alerter` (Soldats par défaut ; corriger toute base, clore toute alerte : `raid.gerer` ; corriger les districts : `raid.districts`) |
| `/serveurs/<serveur>/cibles` | [Cibles de raid](#cibles-de-raid) : galerie des bases repérées, intérêt, fiche, op de raid, archives du wipe | `cible.voir` (Soldats par défaut ; corriger toute fiche, exporter : `cible.gerer`) ; actions strictes : « Gérer le serveur » sans rang du clan n'y a pas accès |
| `/serveurs/<serveur>/clans` | [Clans](#clans) adverses : statut, bilan, notes du staff, affrontements | `clan.voir` (Soldats par défaut ; ajouter, noter : `clan.gerer` ; statut, suppression : `clan.statut`) |
| `/serveurs/<serveur>/minuteurs` | [Minuteurs](#minuteurs) : lancer, mes minuteurs, minuteurs du clan, améliorations, durées de référence | `minuteur.utiliser` (Soldats par défaut ; durées de référence : `minuteur.regler`, Leads) |
| `/serveurs/<serveur>/mates` | [Recherche de mates](#recherche-de-mates) : recherches en cours, joueurs seuls en jeu, abonnements | `mates.chercher` (Soldats par défaut ; clore toute recherche : `mates.gerer`) |
| `/serveurs/<serveur>/notifications` | [Mes notifications](#mes-notifications) : façon d'être prévenu type par type, heures de silence, défauts du serveur | `notifications.regler` (Soldats par défaut ; défauts du serveur : `notifications.defauts`, Leads) |
| `/serveurs/<serveur>/sanctions` | [Sanctions](#sanctions) : membres sanctionnés, historique, avertir, noter, lever | `sanction.voir` (Leads par défaut, ou rôle Modo ; avertir, noter, lever : `sanction.gerer`) |
| `/serveurs/<serveur>/encyclopedie` | [Encyclopédie](#encyclopédie) : braquages, revente et calculateur de sac, trocs de Lenny, clés, cartes, calculateurs | `encyclopedie.consulter` (Soldats par défaut ; corriger : `encyclopedie.modifier` ; lancer en op : `op.creer`) |
| `/serveurs/<serveur>/bons-plans` | [Bons plans](#bons-plans) : liste classée, propositions, relecture | `bonplan.proposer` (Soldats par défaut ; relire, retirer : `bonplan.valider`) |
| `/serveurs/<serveur>/annonces` | [Annonces](#annonces) : historique des annonces Steam du jeu, résumés et annonces du staff | `annonces.voir` (Soldats par défaut ; résumer : `annonces.gerer`, Leads ; publier : `annonces.publier`, Leads) |
| `/serveurs/<serveur>/classements` | [Classements](#classements) : classements par cycle ou de tous les temps, distinctions, résultats du clan, années de prison | `stats.voir` (Soldats par défaut ; déclarer : `stats.declarer` ; corriger un membre : `stats.gerer`) |
| `/serveurs/<serveur>/membres` | [Membres](#membres) : comptes Steam, présence, filtre d'inactivité | `steam.voir` (Soldats par défaut) |
| `/serveurs/<serveur>/membres/<id>` | [Fiche d'un membre](#fiche-dun-membre) | Soi-même, ou `membre.fiche` (Lieutenants par défaut) |
| `/serveurs/<serveur>/activite` | [Heures de jeu](#heures-de-jeu) du clan | `steam.voir` |
| `/serveurs/<serveur>/journal` | [Journal du staff](modules.md#journal-du-staff) | `site.journal` (« Gérer le serveur » par défaut) |
| `/serveurs/<serveur>/permissions` | [Permissions](#permissions) de chaque action | « Gérer le serveur » |
| `/serveurs/<serveur>/configuration` | [État de la configuration](#configuration) | « Gérer le serveur » |
| `/serveurs/<serveur>/sante` | [Santé](#santé) : bot, dernières erreurs | « Gérer le serveur » |
| `/serveurs/<serveur>/guerre?op=<op>` | [Écran de guerre](#écran-de-guerre) : vue plein écran d'une op pour un second moniteur | `op.repondre` (alertes : `raid.alerter` ; en jeu : `steam.voir`, membres du clan) |
| `/serveurs/<serveur>/page-publique` | [Page publique](#page-publique) : activer, rédiger, aperçu | `site.page_publique` (« Gérer le serveur » par défaut) |
| `/clan/<serveur>` | [Page publique](#page-publique) du clan, si elle est activée | Tout le monde, sans connexion |
| `/serveurs/<serveur>/infos` | [Panneaux d'information](#panneaux-dinformation) : règlement, aide, recrutement, acceptations | `infos.regler` (« Gérer le serveur » par défaut) |
| `/tickets`, `/tickets/staff` | Liste et recherche des tickets, statistiques du staff sur 30 jours | Staff des tickets |
| `/logs/<id>` | [Log d'un ticket](#log-dun-ticket) (`?raw=1` : texte brut au format modmailbot) | Staff des tickets (ou lien seul, voir plus bas) |
| `/healthz` | Répond `ok` (health check de la plateforme) | Tout le monde |

Les anciennes adresses `/logs` et `/logs/staff` redirigent vers `/tickets` et `/tickets/staff`, filtres compris.

Le **staff des tickets** est défini par l'option `inboxServerPermission` sur le serveur inbox
([options](tickets-options.md)), comme pour les commandes `!r`, `!close`…

Les pages d'un serveur suivent les niveaux réglés sur Discord avec `/config permission`
([Permissions](modules.md#permissions)) : les « membres du clan » sont ceux qui ont le rôle Soldat (ou un rôle
supérieur). Le site ne fait que refléter ces droits, le bot les vérifie à chaque requête.

## Pages

### Accueil et navigation

Une tuile par serveur avec les pages ouvertes au compte (le dernier serveur ouvert en premier, mémorisé par le
navigateur) ; dans un serveur, un menu latéral (tiroir sur mobile) et un sélecteur de serveur. Une page sans le droit
nécessaire affiche « Accès refusé ».

Sur téléphone, une **barre d'onglets** en bas de l'écran donne quatre raccourcis parmi les pages ouvertes (en direct,
équipes, cycles, membres…) et **Plus** ouvre le menu complet. Les tableaux larges (joueurs en jeu, membres, tickets)
s'affichent en cartes, les boutons font au moins 44 px au doigt.

### En direct

`/serveurs/<serveur>` : la page d'accueil du serveur, relue toutes les minutes en plus de la
[mise à jour en direct](#mise-à-jour-en-direct).

- **Cycles en cours** : serveur de jeu, jour du cycle (J1 à J7), compte à rebours jusqu'au wipe et origine de la date
  (calculée, estimée, saisie). Les objectifs du jour sont sur la page [Cycles](#cycles).
- **Équipes en jeu** : les équipes dont au moins un membre joue, avec le badge **Trio en jeu** quand trois membres
  de l'équipe (remplaçants compris) sont en jeu.
- **Qui est en jeu** : membre, nom Steam, équipe, salon vocal (seulement s'il est visible du compte connecté sur
  Discord) et durée de la session.

Un compte Steam masqué n'apparaît qu'au staff (Lieutenants et au-dessus). Au retour de la connexion Steam, une
notification dit si le compte est lié, refusé, déjà pris par un autre membre ou si la personne n'est pas du clan.

### Palette de commandes

**Ctrl+K** (⌘K sur Mac) ou le bouton **Rechercher** de l'en-tête : un champ unique pour aller à une page du serveur,
changer de serveur, ouvrir la fiche d'un membre (staff), lier son compte Steam ou basculer le thème. La recherche
ignore accents et majuscules (« elodie » trouve « Élodie ») ; seuls les résultats ouverts au compte sont proposés.
Flèches pour choisir, Entrée pour ouvrir, Échap pour fermer ; plein écran sur téléphone.

### Mise à jour en direct

Dans un serveur, les pages se mettent à jour seules quand quelque chose change (équipes, vocaux, cycles et votes,
présence Steam, journal, réglages, bons plans, panneaux d'information), sur Discord comme sur le site. La pastille **En direct** (menu latéral, ou barre
du haut sur téléphone) le confirme ; **Reconnexion…** signale une coupure, le site retente seul et recharge tout à la
reprise.

Le bot n'envoie que le sujet du changement (`equipes`, `cycles`, `steam`…), jamais de données : la page recharge
ensuite ce qu'elle affiche par l'API, avec les droits de la personne. Flux `GET /api/guilds/<serveur>/events`
(`text/event-stream`, membre du serveur, 4 onglets ouverts au plus par personne), avec `Cache-Control: no-cache` et
`X-Accel-Buffering: no` : derrière Nginx ou un autre proxy, ne pas mettre en tampon ni couper les connexions longues
avant une minute (un commentaire de maintien part toutes les 25 s).

### Délier un compte Steam et « Annuler »

Délier un compte Steam ne demande pas de confirmation : la fiche se met à jour tout de suite et une notification
**Annuler** reste 6 secondes. La demande n'est envoyée qu'ensuite (ou aussitôt si l'onglet se ferme) ; un refus du
serveur remet la fiche en l'état avec le message. Clore un cycle ou compléter les équipes avec la réserve demandent
une confirmation.

### Exports CSV

Journal du staff et tickets ont un bouton **Exporter en CSV** qui construit le fichier dans le navigateur (BOM UTF-8,
séparateur `;`) avec toutes les pages du filtre (1 000 lignes au plus).

### Installation sur téléphone

Le site s'installe comme une application (« Bot du groupe ») : sur Android, menu de Chrome → **Ajouter à l'écran
d'accueil** (ou **Installer l'application**) ; sur iPhone, Safari → **Partager** → **Sur l'écran d'accueil**. Il
s'ouvre alors en plein écran, avec son icône.

Un service worker (`/sw.js`) garde en cache les fichiers de l'interface (`/assets/`, immuables) et affiche une page
« Pas de connexion » hors ligne. Il ne met **jamais** en cache l'API (`/api/`) ni la connexion : les données sont
toujours celles du bot. `/sw.js` et `/manifest.webmanifest` sont servis sans cache long (une nouvelle version est
prise au rechargement suivant).

### Cycles

Un cycle suit un serveur de jeu, de son ouverture au wipe (sept jours). La page montre :

- **Cycles en cours**, le prochain wipe d'abord. Avec `cycle.gerer` (Leads) : **Ouvrir un cycle** (serveur saisi
  librement, `eu-01810` devient `EU-0 1810` ; heure d'ouverture ou de wipe), **Corriger le wipe** et **Clore**. Clore
  fige les équipes et passe le cycle à l'archive ; si c'était le dernier cycle ouvert, le vote du prochain serveur
  repart de zéro.
- **Objectifs du cycle** : un objectif par jour (J1 à J7, 100 caractères), affiché sur le panneau Discord. Modifiable
  avec `cycle.objectifs` (Lieutenants) ; un texte vide retire l'objectif.
- **Prochain serveur** : propositions et votes (`cycle.voter`). Une voix par membre : voter pour un autre serveur
  y déplace sa voix ; proposer un serveur ne vote pas pour lui.
- **Archive** : cycles clos, du plus récent au plus ancien, avec leur bilan (objectifs, équipes figées, classement
  du temps de jeu de chacun pendant le cycle).

### Équipes

Les équipes d'un cycle en cours (un sélecteur quand plusieurs cycles sont ouverts). Il faut avoir lié son compte
Steam pour s'inscrire : un bandeau propose de le faire.

- Une équipe a un **trio** (trois titulaires au plus, par ancienneté), des **remplaçants** et un **capitaine**. On
  n'est titulaire que d'une équipe par cycle, remplaçant d'autant qu'on veut.
- Avec `equipe.rejoindre` : **Fonder une équipe** (nom de 32 caractères, couleur facultative), **Prendre la place**
  dans un trio incomplet, **Rejoindre comme remplaçant**, **M'inscrire à la réserve**, quitter.
- Le capitaine modifie ou **reconduit** son équipe dans un autre cycle en cours, et nomme un autre capitaine parmi
  les membres de l'équipe.
- Avec `equipe.gerer` (Leads) : toutes ces actions pour n'importe quelle équipe, **supprimer** une équipe,
  **glisser-déposer** un membre d'une place à l'autre (trio, remplaçants, réserve ; un trio complet refuse le dépôt)
  et **Compléter avec la réserve** (les membres de la réserve, le plus ancien d'abord, rejoignent les trios
  incomplets, le plus près d'être complet d'abord). Un remplaçant reste inscrit à la réserve : il peut encore
  compléter un trio. Au clavier ou au doigt, le menu **⋯** d'un membre propose
  **Déplacer vers…**.

### Ops

Les ops à venir, la plus proche d'abord, puis les dix dernières ops closes. Mêmes règles et mêmes effets que sur
Discord ([Ops](modules.md#ops)) : le message de l'op et le panneau du salon des ops suivent chaque geste fait ici.

- Chaque op montre son horaire (les phases d'un conflit, celle en cours en évidence), son effectif, son serveur de
  jeu, le décompte et le détail des réponses, et la **composition** par trios quand elle suit un cycle en cours.
- Les membres du clan répondent **Présent**, **Retard** ou **Absent** d'un clic, et déclarent leurs absences
  dans **Mes absences** (premier jour, dernier jour, motif visible des lieutenants).
- Avec `op.creer` (Lieutenants) : **Nouvelle op** (le formulaire propose le prochain combat d'un conflit),
  **Clore** (réussie ou échouée, avec une précision) et **Annuler l'op**. Journalisé.
- Avec `op.assiduite` (Lieutenants) : le tableau **Assiduité** sur 7, 30 ou 90 jours (les moins assidus d'abord)
  et les absences déclarées de tout le clan.
- **Agenda (.ics)** télécharge les ops ouvertes et celles du dernier mois au format iCalendar, à importer dans un
  agenda ; une op annulée y reste, marquée annulée.

### Alerte raid

Les alertes en cours, les bases des équipes du cycle, puis les trente dernières alertes closes. Mêmes règles et
mêmes effets que sur Discord ([Alerte raid](modules.md#alerte-raid)) : le message de l'alerte, le panneau du salon
d'alerte et les appels suivent chaque geste fait ici.

- Chaque alerte en cours montre la base visée, qui l'a lancée, l'étape de l'appel (défenseurs en jeu prévenus et
  compte à rebours avant l'appel au rôle Défense, ou rôle appelé), les défenseurs qui arrivent, le vocal de défense
  et le lien vers le message sur Discord.
- Les membres du clan répondent **J'arrive** d'un clic et **alertent** depuis la carte d'une base (après
  confirmation). Une base déjà en alerte n'a plus de bouton.
- Les titulaires d'une équipe **déclarent** ou **modifient** sa base ; avec `raid.gerer` (Lieutenants), toutes les
  bases. Journalisé. Le district se choisit dans la liste des districts connus du serveur ou se saisit librement ;
  le niveau (T1 à T3) n'est demandé que pour un district nouveau. Plus de numéro de terrain : il n'est pas visible
  en jeu ([Districts](modules.md#districts)).
- La section **Districts** liste les districts du serveur, avec le nombre de bases et de cibles de chacun (le
  nombre de cibles seulement avec `cible.voir`). La liste est visible avec `raid.alerter` ou `cible.voir`. Avec
  `raid.districts` (Leads, stricte), chaque district montre aussi qui l'a ajouté (c'est lui qui a fixé le niveau) ;
  **Corriger** change le nom ou le niveau (le nom d'un autre district fusionne les deux : celui qui existait garde
  son nom), et **Retirer** supprime un district qui ne sert plus. Journalisé ; une correction qui ne change rien
  n'écrit rien (« Rien à changer »).
- **Clore** apparaît pour qui a lancé l'alerte, pour qui a répondu « J'arrive » et pour `raid.gerer` : issue
  (repoussé, base raidée, fausse alerte) et clan attaquant. Journalisé.
- L'interrupteur **Rôle Défense**, en haut de la page, pose ou retire son rôle Défense (s'il est réglé).

### Cibles de raid

La galerie des bases adverses repérées : cibles du cycle en cours (les plus soutenues d'abord) ou **archives du
wipe**, filtre de statut, le tout gardé dans l'adresse (`?etat=archives&statut=planifiee`). Mêmes règles et mêmes
effets que sur Discord ([Cibles de raid](modules.md#cibles-de-raid)) : la fiche du forum suit chaque geste fait ici.

- Chaque carte montre la première capture, l'emplacement, le serveur de jeu, le clan supposé, qui l'a repérée et
  le bouton **Intéressé** (un clic ajoute son intérêt, un second le retire ; membres du clan).
- Un clic sur la capture ouvre la **fiche** (`?cible=…`, lien du bouton 🌐 de la fiche Discord) : toutes les
  captures en grand, notes, dates, lien vers la fiche sur Discord.
- L'auteur de la fiche, ou `cible.gerer` (Lieutenants), change le **statut** et **modifie** la fiche (district
  laissé vide : inchangé). Journalisé.
- Avec `op.creer` (Lieutenants) : **Créer l'op de raid** (jour et heure de Paris) sur le serveur de jeu de la
  cible, qui passe « Planifiée ». Journalisé.
- Avec `cible.gerer` : **Exporter en CSV** (toutes les cibles, séparateur `;`). Chaque export est journalisé.
- Une cible close au wipe est en lecture seule.
- La galerie montre 200 cibles au plus (ouvertes d'abord, puis les plus soutenues et les plus récentes) ; l'export
  CSV les contient toutes. Un lien vers une fiche absente de la galerie affiche « Cible introuvable ».
- Les cibles se repèrent sur Discord (`/cible nouvelle` ou le panneau du forum), captures à l'appui.

### Clans

Les clans adverses, filtrables par statut (allié, trêve, neutre, hostile) et par nom ou tag, avec leur bilan
(victoires, défaites, nuls), leur dernier affrontement et le nombre de notes. Mêmes règles que sur Discord
([Clans adverses](modules.md#clans-adverses)) ; chaque écriture est journalisée.

- Un clic sur un clan ouvre sa **fiche** en panneau : statut et depuis quand, notes du staff, historique des
  affrontements (saisis par le staff, alertes raid et ops closes qui nomment le clan).
- Avec `clan.gerer` (Lieutenants), un membre du clan **ajoute** un clan (neutre), le **modifie**, écrit ou retire
  une **note**, et **note** ou retire un affrontement saisi.
- Avec `clan.statut` (Leads), il choisit le **statut** d'un clic (ou dès l'ajout) et **supprime** une fiche.

### Minuteurs

Mêmes règles et mêmes effets que sur Discord ([Minuteurs](modules.md#minuteurs-de-production)) : le tableau du
clan sur Discord suit chaque geste fait ici, et le message privé d'échéance part pareil (selon les
[notifications](modules.md#notifications-personnelles) de chacun).

- **Lancer un minuteur** : un bouton par type, avec la durée calculée pour vous ; nom et durée à la main
  facultatifs (vérifiés avant l'envoi).
- **Mes minuteurs** : temps restant à la seconde, barre d'avancement, **Relancer** et **Arrêter**. Les minuteurs
  terminés restent deux jours.
- **Minuteurs du clan** : tout ce qui tourne, le plus proche d'abord, avec son propriétaire.
- **Mes améliorations** : culture (ventilateur, pompe à eau, lampe UV), réacteur du labo, outils d'ouverture.
- **Durées de référence** (`minuteur.regler`, Leads par défaut) : une valeur par ligne, bornée ; chaque changement
  est journalisé.
- Hors du clan (admin sans rang), la page se consulte mais rien ne se lance.

### Recherche de mates

Les recherches en cours et les groupes formés, les joueurs en jeu sans équipe connectée, ses abonnements, puis les
vingt dernières recherches closes. Mêmes règles et mêmes effets que sur Discord
([Recherche de mates](modules.md#recherche-de-mates)) : le message de la recherche, le panneau du salon, l'appel des
abonnés et le vocal de groupe suivent chaque geste fait ici.

- **Chercher des mates**, en haut de la page : activité, joueurs (vous compris), précision. Grisé tant que vous êtes
  dans une recherche en cours. Journalisé.
- Chaque recherche montre l'activité, les places prises, la précision, le temps avant sa fin, les membres, le vocal
  du groupe formé et le lien vers le message sur Discord. **Rejoindre** prend une place, **Quitter** la rend ;
  **Clore** (après confirmation) apparaît pour qui l'a lancée et pour `mates.gerer`. Journalisé.
- **En jeu sans équipe connectée** : de quoi compléter un groupe (comptes Steam masqués exclus).
- **Mes abonnements** : une case par activité ; cochée, vous êtes appelé sur Discord à chaque nouvelle recherche,
  selon vos [notifications](#mes-notifications) (mention, message privé ou rien).

### Mes notifications

`/serveurs/<serveur>/notifications` (`notifications.regler`, Soldats par défaut) : mêmes réglages que
`/notifications` sur Discord ([Notifications personnelles](modules.md#notifications-personnelles)).

- Pour chaque type : **Message privé**, **Mention**, **Rien**, ou **Défaut** (celui du serveur, rappelé entre
  parenthèses), avec l'origine du réglage qui s'applique. Les rappels d'op sont marqués **imposés**, sans choix.
- **Heures de silence** (heure de Paris) : début et fin au format `HH:MM`, vérifiés avant l'envoi ; **Retirer le
  silence** les efface.
- Avec `notifications.defauts` (Leads), une section **Défauts du serveur** règle le défaut de chaque type, ou le
  remet au défaut d'usine. Journalisé.
- Un admin hors du clan voit la page sans pouvoir enregistrer de réglage personnel.

### Sanctions

Pour le staff (`sanction.voir`) et le rôle Modo. Mêmes règles et mêmes effets que sur Discord
([Sanctions](modules.md#sanctions)) : journal du staff, message privé de l'avertissement, mise à jour en direct.

- **Membres sanctionnés** : avertissements actifs, notes et levées de chacun, du plus récemment sanctionné au plus
  ancien. Un clic ouvre tout son historique (`?membre=<id>` dans l'adresse) ; le bouton 🌐 de `/sanction historique`
  y mène aussi. Aucune exclusion automatique.
- **Dernières sanctions** : les cinquante plus récentes du serveur, levées comprises (barrées, avec qui les a levées
  et pourquoi). Pour un avertissement : prévenu en message privé, message refusé par Discord, ou pas prévenu.
- **Nouvelle sanction** (`sanction.gerer` ou rôle Modo, membre du clan ; « Gérer le serveur » sans rang lit sans rien enregistrer) : un membre du clan, avertissement ou note,
  motif (1 000 caractères) ; pour un avertissement, prévenir le membre en message privé ou non.
- **Lever** : motif facultatif ; jamais une sanction qui vous vise.

### Encyclopédie

Les fiches du jeu et les calculateurs, les mêmes que `/encyclopedie` sur Discord ([Encyclopédie](modules.md#encyclopédie)).

- **Braquages** : butin, temps pour tout ouvrir, matériel et rentabilité ($ par minute et part de chacun) selon le
  groupe (solo, duo, trio). **Lancer en op** (`op.creer`) crée une op de braquage à son nom (titre modifiable), publiée comme toute op.
- **Revente** : prix de base de chaque objet ; en saisissant des quantités, le **sac** s'additionne au multiplicateur
  du niveau de notoriété choisi (objets volés ou cargo). Un objet sans prix connu est signalé, pas compté.
- Chaque outil et chaque clé indique les braquages qui le demandent.
- **Trocs de Lenny**, **Clés** et **Cartes** (liens externes).
- **Calculateurs** : années de prison (règle du cycle), décodeurs (défense nue + fusibles, décodeurs en poche),
  blanchiment (durée pour un montant, montant blanchi en un temps donné).
- Avec `encyclopedie.modifier` (Lieutenants, membres du clan) : **Ajouter**, **Corriger** et **Supprimer** une fiche,
  **Corriger le barème**. Ce qui n'est pas connu se laisse vide. Chaque fiche affiche sa date de vérification et qui
  l'a corrigée. Journalisé ; les pages ouvertes se mettent à jour.
- Le matériel selon ROB RUN Wiki (encart « Selon ROB RUN Wiki », panneau « Matériel par braquage ») n'est pas
  encore affiché sur le site : seulement sur Discord ([Matériel selon ROB RUN Wiki](modules.md#matériel-selon-rob-run-wiki)).

### Bons plans

Les bons plans validés, les plus utiles d'abord, filtrables par catégorie et par une recherche dans le titre et le
texte. Mêmes règles et mêmes effets que sur Discord ([Bons plans](modules.md#bons-plans)) : le panneau du salon
suit chaque geste fait ici.

- **Proposer un bon plan** (membres du clan) : titre, catégorie, texte et lien `https://` facultatif. La
  proposition attend la relecture du staff.
- **Utile** vote 👍 pour un bon plan validé, ou retire son vote ; pas pour le sien.
- **À relire** (`bonplan.valider`, Lieutenants) : chaque proposition en attente avec **Valider** et **Refuser**
  (motif facultatif, montré à l'auteur). Personne ne relit ses propres propositions. Journalisé.
- **Mes propositions** : leur statut (en attente, validé, refusé avec le motif, retiré). L'auteur **retire** une
  proposition encore en attente ; le staff retire un bon plan validé (journalisé).

### Annonces

Les cinquante dernières annonces Steam du jeu, la plus récente d'abord ([Annonces](modules.md#annonces)).

- Chaque annonce montre son titre, sa date, son auteur et son état : **publiée sur Discord** (avec le lien vers le
  message), **en attente de publication**, ou **non publiée** (antérieure au réglage du salon, ou refusée par Discord pendant plus de 7 jours). La patch note
  complète se déplie (la plus récente est ouverte), avec le lien **Voir sur Steam**.
- Le résumé du staff s'affiche en tête (« En bref »), avec son auteur.
- Avec `annonces.gerer` (Leads) et membre du clan : **Rédiger un résumé** / **Modifier le résumé** (1000 caractères ;
  vider le champ le retire). Le message Discord suit ; journalisé.
- **Publier une annonce** (`annonces.publier`, Leads, et membre du clan) : le même message que `/annonces publier`
  ([Annonce libre du staff](modules.md#annonce-libre-du-staff)). Salon (seuls ceux où le bot peut écrire et que vous
  voyez sont proposés), titre, texte en Markdown Discord, couleur (pastilles ou code `#RRGGBB`), image `https://`
  facultative, mention (aucune par défaut, @here, @everyone ou un rôle mentionnable ; @here et @everyone demandent que
  vous ayez vous-même le droit de les mentionner dans le salon). L'**aperçu** à côté montre le bandeau, le
  titre, le texte brut et la mention ; les images hébergées ailleurs que sur Discord y restent un lien. Journalisé.
- **Annonces du staff** : les vingt dernières publiées (depuis Discord ou le site), dans les salons que vous voyez,
  avec l'auteur, le salon, la date et le lien vers le message.

### Classements

Classements du clan pour un cycle (le cycle en cours par défaut, sinon le dernier clos) ou **de tous les temps**,
au choix en haut de la page (`?cycle=<cycle>` ou `?cycle=tout` dans l'adresse). Mêmes calculs que `/stats` sur
Discord ([Stats et classements](modules.md#stats-et-classements)) : seuls les membres actuels du clan apparaissent.

- **Résultats du clan** : ops réussies sur ops closes (taux de réussite), raids repoussés, bases raidées, fausses
  alertes.
- **Distinctions** du cycle : le premier de chaque catégorie, ex æquo compris ; provisoires tant que le cycle est en
  cours. Elles sont recalculées à chaque visite : le bilan du wipe garde celles du moment de la clôture.
- **Classements** : temps de jeu, assiduité aux ops, défenses rejointes, temps de réponse, années de prison, temps
  total Steam ; votre ligne est mise en avant et votre place rappelée. Le **temps total Steam** est le dernier relevé
  quotidien du compte, le même quelle que soit la période choisie, sans distinction ; les détails de jeu privés et
  les comptes masqués n'y figurent pas.
- **Années de prison** : les membres du clan déclarent les leurs pour le cycle montré, jusqu'à 48 h après le wipe ;
  avec `stats.gerer`, le staff choisit un membre et corrige sa déclaration, même hors délai. Journalisé.

La page se recharge en direct quand un cycle, une op ou une alerte change, et à chaque déclaration.

### Écran de guerre

Une vue plein écran, lisible de loin, pour un second moniteur pendant une op. Elle s'ouvre depuis le bouton 🖥️
**Écran de guerre** du message de l'op sur Discord (sur cette op) ou depuis la page [Ops](#ops), et couvre toute la
fenêtre ; **Plein écran** passe le navigateur en plein écran, **Fermer** revient aux ops.

- **En tête** : l'op suivie, sa phase en cours (enchères ou revendications, pause, combat), le compte à rebours à la
  seconde jusqu'à la prochaine échéance (ouverture ou fin de phase pour un conflit, début puis fin prévue sinon) et
  les **places manquantes** sur l'effectif visé (présents et retards comptés).
- **Trios** : pour une op qui suit un cycle en cours, qui vient dans chaque trio (retards marqués), les places
  libres et les membres proposés pour les combler, puis ceux qui viennent sans place dans un trio ; sinon, la liste
  des présents. Une op d'un autre jour affiche sa date avec l'heure.
- **Alertes raid** (`raid.alerter`) : les alertes ouvertes, la plus récente d'abord, avec les défenseurs qui
  arrivent. L'encadré passe au rouge dès qu'une alerte est ouverte.
- **En jeu** (`steam.voir`, membres du clan) : qui est en jeu avec son équipe, et **Pas vus en jeu** : ceux qui
  ont répondu Présent ou Retard sans y être vus (un compte Steam masqué n'apparaît qu'au staff).
- Un encadré qui ne se charge pas l'affiche en rouge (« Alertes indisponibles ») au lieu de disparaître.

L'écran suit l'op de l'adresse (`?op=`) ; sans elle, ou une fois cette op close, il suit l'op en cours (dès
l'ouverture des enchères d'un conflit, ou 30 minutes avant le début d'une autre op). Une op qui déborde sa fin
prévue sans être close reste suivie jusqu'à 6 heures après, tant que la suivante n'a pas commencé ; ensuite, l'écran
passe à la prochaine. Les autres
ops ouvertes s'affichent en boutons pour basculer. Il suit la [mise à jour en direct](#mise-à-jour-en-direct) des
ops, du raid et de Steam. Sur grand écran, rien ne défile : les listes trop longues sont coupées (« … et 3 de
plus ») ; sur téléphone, la page défile en hauteur.

### Membres

Tous les membres du clan avec leur compte Steam, ce qu'ils font en ce moment (en jeu, autre jeu, en ligne, hors
ligne, profil privé) et leur temps de jeu sur 7 jours. Recherche par nom, filtre **Inactifs depuis** 3, 7, 14 ou
30 jours (jamais vu en jeu compte comme inactif ; un membre en jeu ne l'est jamais) et, pour le staff,
**Sans compte lié**. Les filtres sont gardés dans l'adresse.

Un compte masqué ou non lié n'est visible que du staff (Lieutenants et au-dessus) et du membre lui-même.

### Fiche d'un membre

**Ma fiche** dans le menu, ou un nom dans la liste des membres (staff). Compte Steam, présence, créneau habituel,
équipes des cycles en cours et temps de jeu des 30 derniers jours (graphique et tableau des valeurs).

- Sous le temps mesuré par le bot : **Temps total Steam** et **2 dernières semaines (Steam)**, relevés une fois par
  jour sur le compte lié (avec la date du relevé, aussi quand les détails sont privés). Des détails de jeu privés sur
  Steam affichent « Détails de jeu privés sur Steam » et la marche à suivre pour les rendre publics ; « pas encore
  relevé » avant le premier relevé.

- **Lier mon compte Steam** passe par la connexion Steam (compte prouvé). On peut **masquer** son compte aux autres
  membres ou le **délier** (le temps de jeu enregistré est effacé).
- Le **créneau** (« 21 h - 1 h », 40 caractères) se règle sur sa propre fiche, ou par le staff (`equipe.gerer`).
- Avec `steam.lier_autrui` (Leads) : lier en secours le compte d'un autre membre (lien du profil ou SteamID64,
  compte marqué non prouvé) ou le délier.

### Heures de jeu

Carte de chaleur du temps de jeu du clan par jour de la semaine et par heure (heure de Paris), sur 7, 14, 28 ou
90 jours, et les cinq meilleurs créneaux (le plus de membres différents en jeu). Seuls les comptes visibles du compte
connecté sont comptés.

### Permissions

Le tableau de [`/config permission`](modules.md#permissions) : rôles Soldat, Lieutenant et Lead, puis chaque action
par module avec son niveau (liste déroulante), le niveau par défaut et les actions strictes. Seules les lignes
modifiées sont envoyées ; chaque ligne peut revenir à son niveau par défaut.

### Configuration

Pour chaque module (cycles, Steam, équipes, vocaux, permissions…) : prêt, incomplet ou non utilisé, avec ce qui
manque et la commande Discord qui corrige (comme `/config etat`).

Section **Accueil** (`accueil.regler`, la seule de la page pour qui a ce droit sans « Gérer le serveur ») : les réglages de [`/config accueil`](modules.md#accueil) (salon de
bienvenue, texte d'introduction, image, salons cités, salon des départs et bascule des départs), avec l'aperçu des
deux messages tel que Discord les affichera, à votre nom. Une image hébergée hors de Discord est envoyée avec le
message mais n'apparaît pas dans l'aperçu (le site ne charge que les images de Discord). Un salon réglé puis
supprimé apparaît comme « #salon supprimé » et l'enregistrement est refusé tant qu'il n'est pas remplacé. Chaque enregistrement est
journalisé, comme depuis Discord ; les autres modules se règlent avec `/config` sur Discord. Si le bot n'a pas les
droits pour publier dans le salon de bienvenue ou des départs, les réglages sont enregistrés quand même et un
avertissement, au-dessus du formulaire, dit quel droit manque dans quel salon.

### Santé

Réservée à « Gérer le serveur », dans la section Réglages :

- **Gateway Discord** : shards connectés et latence moyenne ; **en ligne depuis**, taille de la base (journal WAL
  compris), **version** du bot et commit compilé (variable `GIT_COMMIT` à la compilation, par exemple
  `docker build --build-arg GIT_COMMIT=$(git rev-parse HEAD) .`).
- **Dernières erreurs** : les 100 derniers avertissements et erreurs du journal du bot depuis le démarrage (date,
  module, message court, sans autre donnée). Ne sont montrés que ceux qui concernent ce serveur ; ceux sans serveur
  (connexion à Discord, base…) ne sont visibles que pour qui administre tous les serveurs du bot.

### Page publique

Dans la section Réglages, pour `site.page_publique` (« Gérer le serveur » par défaut) : un interrupteur **Publier la
page**, le nom, le logo (image Discord), le texte, l'effectif (affiché ou non) et le lien « Postuler » (invitation
Discord), avec un **aperçu** à côté qui suit la saisie. **Enregistrer** remplace tous les réglages et journalise ;
il faut aussi le rôle membre du clan (rien n'est enregistré au nom de quelqu'un hors du clan). Une fois publiée,
**Voir la page** ouvre `/clan/<serveur>`.

La page `/clan/<serveur>` se lit **sans connexion** (`GET /api/public/<serveur>`) : nom, logo, texte, effectif (un
nombre) et bouton « Postuler », rien d'autre. Désactivée, jamais réglée ou serveur inconnu : « page introuvable »
(404). Comme tout le site, elle s'[installe sur téléphone](#installation-sur-téléphone) et n'est pas indexée par les
moteurs de recherche.

### Panneaux d'information

Dans la section Réglages, pour `infos.regler` (« Gérer le serveur » par défaut) : un formulaire par panneau
([règlement, « Besoin d'aide ? », recrutement](modules.md#panneaux-dinformation)) avec le titre, le texte, l'image,
le pied de page (règlement) ou l'interrupteur **Recrutement ouvert**, et un **aperçu** qui suit la saisie (textes par
défaut si un champ est vide, recrutement fermé sans bouton). Chaque panneau indique son salon, ou la commande
`/config infos …` pour le publier ; si le bot ne peut pas y écrire, un avertissement (« Panneau non publié » ou
« Panneau pas à jour ») dit quel droit lui manque. **Enregistrer** journalise et met le panneau à jour sur Discord ;
il faut aussi le rôle membre du clan. Si le panneau n'a pas pu être publié (droit manquant, refus de Discord), le
texte reste enregistré, un avertissement le dit et reste affiché sous le titre du panneau. En bas, les
**acceptations du règlement** : rôle posé par « J'accepte », nombre et dernières personnes (date notée pour les
membres du clan).

### Tickets

Recherche par pseudo, identifiant Discord, numéro de ticket (`42` ou `#42`) ou texte d'un message, filtre par
statut, qui a pris le ticket en charge. `/tickets/staff` : sur 30 jours, tickets ouverts, créés, fermés et sans
réponse, délai médian de première réponse, et l'activité de chaque membre du staff.

### Log d'un ticket

- Messages de l'utilisateur, réponses du staff (numéro, rôle affiché, anonymat), notes internes, commandes,
  réponses modifiées (avant / après) et supprimées.
- Markdown Discord complet (rendu par le bot) : spoilers, code, liens masqués, émojis, mentions avec les vrais noms.
- Images en aperçu, fichiers en lien, embeds résumés ; heures dans le fuseau du lecteur.
- Filtres **Échanges seulement** et **Détails techniques**, lien **Texte brut** (`?raw=1`, format exact de
  modmailbot, servi directement par le bot).

### API

L'interface ne lit que l'API JSON `/api/*`. Sa spécification OpenAPI 3.1 est servie sur `/api/openapi.json` et
versionnée dans `ui/openapi.json` (un test échoue si elle n'est plus à jour : `UPDATE_OPENAPI=1 cargo test
openapi_spec_is_up_to_date`). Les écritures exigent `Content-Type: application/json` et l'en-tête
`X-Requested-With: fetch` (protection contre les requêtes d'un autre site), en plus du cookie `SameSite=Lax`.

## Sécurité

- La session est un cookie signé (HMAC-SHA256, clé dérivée du token du bot), `HttpOnly`, `SameSite=Lax`,
  `Secure` en HTTPS, valable **7 jours**. Régénérer le token du bot déconnecte tout le monde.
- Seule la [page publique](#page-publique) (`/api/public/<serveur>`) se lit sans connexion ; ses champs forment
  une liste blanche (nom, logo, texte, effectif, lien « Postuler »).
- Les droits sont recalculés à **chaque requête** : retirer un rôle ou une permission coupe l'accès
  immédiatement, sans attendre l'expiration de la session.
- En-têtes stricts : CSP sans script externe ni script en ligne (images seulement du site et du CDN de
  Discord ; manifeste et service worker du site seulement), pas d'intégration dans une autre page, pas
  d'indexation par les moteurs de recherche.

**Sans `DISCORD_CLIENT_SECRET`**, la connexion est désactivée : les logs restent lisibles par leur lien
(identifiant non devinable, comme dans modmailbot) et l'accueil indique que la connexion n'est pas
configurée. Déconseillé en production : n'importe qui ayant reçu un lien de log peut le lire.

**Connexion Steam.** `GET /auth/steam?serveur=<id>` (connexion Discord requise) envoie chez Steam (OpenID 2.0) ;
`GET /auth/steam/retour` fait confirmer l'assertion par Steam (`check_authentication`), puis lie le SteamID64 au
membre connecté (compte prouvé). Un nonce voyage dans l'adresse de retour et dans un cookie signé lié au membre et
au serveur. Issue renvoyée sur `/serveurs/<id>?steam=lie|refuse|pris|non-membre|erreur`.
