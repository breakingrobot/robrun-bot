#!/bin/sh
# Entrée de l'image : le bot ne tourne pas en root.
#
# Le conteneur démarre en root le temps de donner au compte `bot` les dossiers
# de données (un volume monté appartient à root, comme ceux des images
# précédentes), puis lâche ses droits pour de bon avant de lancer le bot.
# Lancé avec un autre utilisateur (`--user 10001`, plateforme qui interdit root),
# il démarre le bot tel quel, après avoir vérifié qu'il peut écrire ses données.
set -eu

if [ "$(id -u)" = 0 ]; then
    for dir in /app/data /app/prisma /app/logs /app/attachments; do
        if [ -d "$dir" ]; then
            chown -R bot:bot "$dir"
        fi
    done
    exec setpriv --reuid bot --regid bot --init-groups --no-new-privs robrun-bot "$@"
fi

# Sans root, rien ne peut reprendre un volume : mieux vaut le dire que d'échouer à l'ouverture de la base.
if [ -d /app/data ] && ! [ -w /app/data ]; then
    echo "Le dossier /app/data n'est pas accessible en écriture pour l'utilisateur $(id -u)." >&2
    echo "Donnez le volume à cet utilisateur (chown -R $(id -u) sur le volume, ou fsGroup $(id -g) sur" >&2
    echo "Kubernetes), ou laissez le conteneur démarrer en root : il lâche ses droits tout seul." >&2
    exit 1
fi
exec robrun-bot "$@"
