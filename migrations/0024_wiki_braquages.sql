-- ROB RUN Wiki : matériel des braquages (perceuses, clés, clé USB…) relu chaque jour sur robrunwiki.com.
--
-- Les données du wiki sont les mêmes pour tous les serveurs Discord : "WikiTarget" et "WikiSync" sont
-- globales, sans "guildId". Seul le panneau (salon, message) est propre à un serveur ("WikiConfig").

-- Une cible par page lue : braquage (`robberies/…`) ou bâtiment à portes verrouillées (`buildings/…`).
-- Une page devenue illisible garde sa dernière version valide.
CREATE TABLE IF NOT EXISTS "WikiTarget" (
    -- Chemin de la page sans la langue (« buildings/city_bank »).
    "slug" TEXT NOT NULL PRIMARY KEY,
    -- heist | building
    "kind" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    -- Page source : lien actif des crédits.
    "url" TEXT NOT NULL,
    -- Faits retenus (lieu, statut, portes, matériel), en JSON au format du bot : jamais le HTML du wiki.
    "data" TEXT NOT NULL,
    -- Date de vérification (AAAA-MM-JJ) et version du jeu annoncées par le wiki ; NULL : non indiquées.
    "checkedOn" TEXT,
    "gameVersion" TEXT,
    -- Dernière lecture réussie de la page.
    "fetchedAt" DATETIME NOT NULL
);

-- État de la synchronisation, une seule ligne : pour `/config etat` et l'échéance de la prochaine lecture.
CREATE TABLE IF NOT EXISTS "WikiSync" (
    "id" INTEGER NOT NULL PRIMARY KEY CHECK ("id" = 1),
    -- Dernier passage, réussi ou non.
    "lastAttemptAt" DATETIME,
    -- Dernier passage où toutes les pages ont été lues.
    "lastSuccessAt" DATETIME,
    -- Ce qui a échoué au dernier passage ; NULL : rien.
    "lastError" TEXT,
    -- Pages lues et pages illisibles au dernier passage.
    "pagesRead" INTEGER NOT NULL DEFAULT 0,
    "pagesFailed" INTEGER NOT NULL DEFAULT 0
);

-- Panneau « Matériel par braquage » d'un serveur (`/config wiki salon:#…`), édité en place.
CREATE TABLE IF NOT EXISTS "WikiConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau ; NULL : pas de panneau (`/config wiki arreter:true`).
    "channelId" TEXT,
    -- Message du panneau publié dans ce salon.
    "panelMessageId" TEXT,
    "updatedAt" DATETIME NOT NULL
);
