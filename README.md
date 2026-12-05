# Bot Discord

Bot Discord pour un clan de joueurs organisé en cycles de jeu, écrit en Rust ([Twilight](https://twilight.rs)) avec
SQLite et livré sous forme d'image Docker.

| Module | En bref |
|---|---|
| **Cycle** | Ouverture et clôture d'un cycle sur un serveur de jeu, date du wipe, objectifs du jour, vote du prochain serveur, rappels et bilan. |
| **Steam** | Liaison du compte Steam, présence en jeu, temps de jeu, créneau habituel, accueil des nouveaux membres. |
| **Équipes** | Trios de titulaires, remplaçants et réserve par cycle, capitaine, reconduction, salon vocal d'équipe. |
| **Vocaux** | Vocaux à la demande, créés en rejoignant un salon d'entrée et supprimés une fois vides. |
| **Candidatures et tickets** | Modmail compatible [Dragory/modmailbot](https://github.com/Dragory/modmailbot) : tickets par message privé, boutons de prise en charge, acceptation ou refus d'une candidature. |
| **Installation** | `/config installer` crée les rôles, catégories et salons, règle les modules et publie les panneaux ; `/config etat` vérifie le tout. |
| **Site web** | Interface React : en direct, cycles, équipes, membres, heures de jeu, fiche, journal, permissions, configuration, logs des tickets. Connexion Discord. |

## Démarrage rapide

1. **Créer le bot** sur le portail Discord, activer les intents et l'inviter : [docs/discord.md](docs/discord.md).
2. **Déployer** l'image (Northflank ou Docker) avec un volume sur `/app/data` et le port `8890` public :
   [docs/deploiement.md](docs/deploiement.md), qui contient une checklist complète.
3. **Installer** sur Discord avec `/config installer`, vérifier avec `/config etat` et, si besoin, régler qui peut
   faire quoi (`/config permission`) : [docs/modules.md](docs/modules.md).

Le bot crée ses bases et déploie ses slash commands tout seul au démarrage.

## Documentation

| Page | Contenu |
|---|---|
| [Discord](docs/discord.md) | Application, token, intents, invitation et permissions |
| [Déploiement](docs/deploiement.md) | Checklist, Northflank, Docker, variables d'environnement, reprise des données |
| [Site web](docs/site-web.md) | HTTPS, connexions Discord et Steam, pages, sécurité |
| [Modules](docs/modules.md) | Commandes, permissions, configuration et utilisation de chaque module |
| [Tickets](docs/tickets.md) | Fonctionnement, mise en place, boutons, commandes, reprise de modmailbot |
| [Options des tickets](docs/tickets-options.md) | Toutes les options reconnues, avec leurs valeurs par défaut |
| [Dépannage](docs/depannage.md) | Problèmes fréquents et leurs causes |
| [Développement](docs/developpement.md) | Mise en route avec mise (Windows compris), tâches, qualité et agents de code, structure du code |
