# Dépannage

| Symptôme | Cause probable |
|---|---|
| « DISCORD_TOKEN manquant » ou erreur 401 | Token absent ou régénéré : mettre à jour `DISCORD_TOKEN`. |
| `Disallowed intents` au démarrage | Intent privilégié non activé ([Discord](discord.md#application-et-token)). |
| Les slash commands n'apparaissent pas | Invitation sans `applications.commands`, ou `DISCORD_GUILD_IDS` vide (jusqu'à une heure). Recharger Discord (Ctrl+R). |
| `/config` invisible | Normal sans « Gérer le serveur ». Les autres commandes sont visibles de tous ; qui peut faire quoi se règle avec `/config permission`. |
| « … est réservé aux lieutenants et leads » | Niveau de l'action (`/config permission` sans option pour tout voir). Vérifier aussi les rôles lieutenant, lead et membre de `/config permission`. |
| Le bot quitte un serveur dès qu'il le rejoint | Serveur absent de `DISCORD_GUILD_IDS`. |
| Candidature acceptée sans rôle membre | « Gérer les rôles » manquante, ou rôle membre au-dessus de celui du bot. |
| Vocal à la demande créé mais membre non déplacé | « Se connecter » ou « Déplacer des membres » manquante ([Discord](discord.md#inviter-le-bot)). |
| Liste des membres vide, boutons de candidature absents, accueil Steam non envoyé | *Server Members Intent* désactivé. |
| Aucune réaction aux messages privés ni aux `!commandes` | Module ticket non configuré (`module ticket désactivé` dans les logs) ou *Message Content Intent* désactivé. |
| `!reply` ne fait rien | Auteur non reconnu comme staff : vérifier `inboxServerPermission`. |
| Liens de logs injoignables | `MM_URL`/`WEB_URL` non défini ou port 8890 non public ([site web](site-web.md#1-adresse-publique-en-https)). |
| Le site ne répond pas, ou health check en échec | Port `8890` non exposé en HTTP, ou `PORT`/`port` modifié sans adapter le port Northflank. Vérifier `serveur web démarré` dans les logs. |
| « Connexion non configurée » sur le site | `DISCORD_CLIENT_SECRET` ou `WEB_URL` manquant. |
| Discord affiche « redirect_uri invalide » | Redirection `<WEB_URL>/auth/callback` absente du portail (OAuth2 → Redirects), ou `WEB_URL` différent de l'adresse réelle. |
| « Accès refusé » après connexion | Compte hors du staff des tickets (`inboxServerPermission`), ou sans le niveau de la page (`/config permission`). |
| Boutons du ticket sans effet | Membre hors du staff, ou ticket déjà fermé. |
| Tickets en forum : « Missing Permissions » | Le bot n'a pas *Gérer les fils* / *Envoyer des messages dans les fils* sur le forum. |
| `config.ini` ignoré dans Docker | Le fichier doit être sur le volume et indiqué par `MODMAIL_CONFIG=/app/data/config.ini`. |
| Tout le monde est déconnecté du site | Token du bot régénéré : la clé des sessions en dépend. Se reconnecter. |
| Tableau de bord figé | Message supprimé ou salon inaccessible : relancer `/config <module>`. |

Plus de détails dans les logs avec `RUST_LOG=debug`.
