# Créer le bot sur Discord

## Application et token

1. [Portail développeur Discord](https://discord.com/developers/applications) → **New Application**.
2. Onglet **Bot** → **Reset Token** : le token est la valeur de `DISCORD_TOKEN`. Ne jamais le partager ;
   s'il fuite, le régénérer.
3. Toujours dans **Bot**, section *Privileged Gateway Intents* :
   - **Server Members Intent** : toujours (liste des membres, départs, messages de bienvenue et de départ du
     module [Accueil](modules.md#accueil)) ;
   - **Message Content Intent** : avec le [module ticket](tickets.md) (commandes `!` du staff dans les salons et
     fils des tickets).
4. Onglet **OAuth2** : *Client Secret* et redirection du site web, voir
   [Site web → Connexion Discord](site-web.md#2-connexion-discord).

## Inviter le bot

Remplacer `CLIENT_ID` par l'*Application ID* (onglet **General Information**) :

```
https://discord.com/oauth2/authorize?client_id=CLIENT_ID&scope=bot+applications.commands&permissions=2252195272846928
```

Le rôle créé pour le bot reçoit ces permissions :

| Permission | Pour |
|---|---|
| Voir les salons, Envoyer des messages, Intégrer des liens, Joindre des fichiers, Voir l'historique | Tous les modules |
| Gérer les messages | Suppression des commandes de ticket |
| Épingler des messages | En-tête des tickets (`pinThreadHeader`) |
| Gérer les rôles | Rôle membre posé à l'acceptation d'une candidature, rôles des rangs créés par `/config installer`, accès aux vocaux d'équipe, rôle Défense de l'alerte raid (le rôle du bot doit être au-dessus) |
| Gérer les salons | Salons de tickets, vocaux d'équipe, d'op, de défense et à la demande, salons créés par `/config installer` |
| Se connecter, Déplacer des membres | Vocaux à la demande : y déplacer le membre, ou le sortir du salon d'entrée ; y déplacer un groupe de mates complet |
| Gérer les fils, Créer des fils privés, Envoyer des messages dans les fils | Fils d'équipe (créés et supprimés par le bot), tickets en fils de forum (`newThreadForumId`), fiches des cibles de raid (publiées dans le forum, archivées et verrouillées au wipe) |
| Créer des fils publics | Fil de discussion de chaque op, ouvert sur son message |
| Parler, Vidéo, Utiliser la détection de voix | Accordés aux membres d'une équipe sur son vocal (le bot ne peut accorder que ce qu'il a) |
| Mentionner @everyone, @here et tous les rôles | Ping des rôles non mentionnables |
| Ajouter des réactions | Option `reactOnSeen` des tickets |

Deux réglages restent à faire à la main :

- **Ordre des rôles** (*Paramètres du serveur → Rôles*) : le rôle du bot doit être **au-dessus** du rôle
  membre (Soldat), qu'il pose à l'acceptation d'une candidature.
- **Catégories privées** (tickets) : si `@everyone` ne les voit pas, y ajouter le rôle
  du bot avec *Voir le salon*, *Envoyer des messages*, *Gérer les salons* et *Gérer les permissions*.
  Pour un **forum de tickets**, même chose sur le forum, avec *Gérer les fils* et *Envoyer des messages
  dans les fils*.

## Copier un identifiant

**Paramètres utilisateur → Avancés → Mode développeur**, puis clic droit sur un serveur, un salon ou un
rôle → **Copier l'identifiant**.
