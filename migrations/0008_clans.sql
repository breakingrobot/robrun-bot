-- Clans adverses : fiche par clan (nom, tag, statut diplomatique), notes du
-- staff et affrontements saisis à la main. Les affrontements tirés des alertes
-- raid et des ops closes ne sont pas recopiés : ils sont retrouvés à la lecture.

CREATE TABLE IF NOT EXISTS "RivalClan" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    -- Tag sans crochets (lettres et chiffres) ; NULL : pas de tag connu.
    "tag" TEXT,
    -- ALLIE | TREVE | NEUTRE | HOSTILE
    "status" TEXT NOT NULL DEFAULT 'NEUTRE',
    "statusChangedAt" DATETIME NOT NULL,
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL
);
-- Un nom et un tag désignent un seul clan par serveur, sans tenir compte de la casse.
CREATE UNIQUE INDEX IF NOT EXISTS "RivalClan_guildId_name_idx" ON "RivalClan"("guildId", "name" COLLATE NOCASE);
CREATE UNIQUE INDEX IF NOT EXISTS "RivalClan_guildId_tag_idx" ON "RivalClan"("guildId", "tag" COLLATE NOCASE)
    WHERE "tag" IS NOT NULL;

-- Note du staff sur un clan (donnée sensible : visible à partir de Soldat).
CREATE TABLE IF NOT EXISTS "RivalClanNote" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "clanId" TEXT NOT NULL REFERENCES "RivalClan"("id") ON DELETE CASCADE,
    "authorId" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "RivalClanNote_guildId_clanId_idx" ON "RivalClanNote"("guildId", "clanId", "createdAt");

-- Affrontement saisi par le staff (ce que ni les alertes ni les ops ne disent).
CREATE TABLE IF NOT EXISTS "RivalClanClash" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "clanId" TEXT NOT NULL REFERENCES "RivalClan"("id") ON DELETE CASCADE,
    "occurredAt" DATETIME NOT NULL,
    -- VICTOIRE | DEFAITE | NUL, vu du clan
    "outcome" TEXT NOT NULL,
    "note" TEXT,
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "RivalClanClash_guildId_clanId_idx" ON "RivalClanClash"("guildId", "clanId", "occurredAt");
