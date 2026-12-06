#!/bin/sh
# Entrée de l'image : le bot ne tourne pas en root.
#
# Le conteneur démarre en root le temps de donner au compte `bot` les dossiers
# de données (un volume monté appartient à root, comme ceux des images
# précédentes), puis lâche ses droits pour de bon avant de lancer le bot.
# Lancé avec un autre utilisateur (`--user`), il démarre le bot tel quel.
set -eu

if [ "$(id -u)" = 0 ]; then
    for dir in /app/data /app/prisma /app/logs /app/attachments; do
        if [ -d "$dir" ]; then
            chown -R bot:bot "$dir"
        fi
    done
    exec setpriv --reuid bot --regid bot --init-groups --no-new-privs robrun-bot "$@"
fi
exec robrun-bot "$@"
