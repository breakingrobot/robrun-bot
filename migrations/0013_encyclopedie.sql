-- Encyclopédie : fiches du jeu (objets, trocs de Lenny, braquages, clés, cartes)
-- et barème des calculateurs, propres à chaque serveur et corrigeables depuis le site.

-- Barème des calculateurs ; la ligne existe dès que les fiches du serveur ont
-- été amorcées (une fiche supprimée n'est donc jamais recréée).
CREATE TABLE IF NOT EXISTS "EncyclopedieConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Multiplicateurs de revente par niveau de notoriété (1 à 5), en %, séparés par des virgules.
    "stolenPercent" TEXT NOT NULL DEFAULT '100,110,120,135,150',
    "cargoPercent" TEXT NOT NULL DEFAULT '100,105,110,115,125',
    -- Argent blanchi par heure au bureau nu.
    "launderingPerHour" INTEGER NOT NULL DEFAULT 162000,
    -- Défense retirée par un décodeur I, II, III ; ajoutée par un fusible I, II, III.
    "decoders" TEXT NOT NULL DEFAULT '1,3,5',
    "fuses" TEXT NOT NULL DEFAULT '1,3,5',
    "decoderSeconds" INTEGER NOT NULL DEFAULT 12,
    -- Date à laquelle le barème a été vérifié (JJ du relevé ou de la dernière correction).
    "checkedOn" DATE NOT NULL,
    -- NULL : valeurs de départ, jamais corrigées.
    "updatedById" TEXT,
    "updatedAt" DATETIME NOT NULL,
    "seededAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "EncyclopedieFiche" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- objet, troc, braquage, cle, carte
    "kind" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    -- Prix de revente de base (objet) ou butin (braquage), en $ ; NULL : inconnu.
    "price" INTEGER,
    -- Braquage : temps pour tout ouvrir.
    "durationSeconds" INTEGER,
    -- Braquage : matériel, un objet par ligne.
    "material" TEXT NOT NULL DEFAULT '',
    -- Troc : ce que Lenny demande en échange.
    "gives" TEXT,
    -- Carte : lien.
    "url" TEXT,
    "notes" TEXT,
    -- D'où vient la donnée (relevé, patch…).
    "source" TEXT,
    -- Date à laquelle la fiche a été vérifiée.
    "checkedOn" DATE NOT NULL,
    -- NULL : fiche de départ, jamais corrigée.
    "updatedById" TEXT,
    "updatedAt" DATETIME NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS "EncyclopedieFiche_guildId_kind_name_key"
    ON "EncyclopedieFiche"("guildId", "kind", "name" COLLATE NOCASE);
