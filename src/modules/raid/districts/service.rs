//! Base des districts : référentiel d'un serveur, alimenté par les déclarations
//! (bases d'équipe, cibles) et corrigé par le staff. Toute requête est bornée
//! au serveur (`"guildId"`).

use super::{Input, Named, key, settle};
use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// District du référentiel avec ce qui s'en sert.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Listed {
    #[sqlx(flatten)]
    pub district: Named,
    /// Bases d'équipe (tous cycles) et cibles placées dans ce district.
    pub bases: i64,
    pub cibles: i64,
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Named>> {
    Ok(sqlx::query_as(r#"SELECT "id", "name", "tier" FROM "District" WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

/// District d'après son nom, sans tenir compte de la casse ni des espaces en trop.
pub async fn find(db: &SqlitePool, guild: &str, name: &str) -> Result<Option<Named>> {
    Ok(sqlx::query_as(r#"SELECT "id", "name", "tier" FROM "District" WHERE "guildId" = ? AND "nameKey" = ?"#)
        .bind(guild)
        .bind(key(name))
        .fetch_optional(db)
        .await?)
}

/// Districts d'un serveur, par nom.
pub async fn list(db: &SqlitePool, guild: &str) -> Result<Vec<Listed>> {
    Ok(sqlx::query_as(
        r#"SELECT d."id", d."name", d."tier",
               (SELECT COUNT(*) FROM "RaidBase" b WHERE b."guildId" = d."guildId" AND b."districtId" = d."id")
                   AS "bases",
               (SELECT COUNT(*) FROM "Cible" c WHERE c."guildId" = d."guildId" AND c."districtId" = d."id")
                   AS "cibles"
           FROM "District" d WHERE d."guildId" = ? ORDER BY d."nameKey""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// District d'une déclaration : celui du référentiel (niveau connu, un écart
/// est refusé), ou un nouveau, ajouté avec le niveau saisi.
pub async fn resolve(
    db: &SqlitePool,
    guild: &str,
    input: &Input,
    by: &str,
    now: DbTime,
) -> Result<Result<Named, String>> {
    let known = find(db, guild, &input.name).await?;
    let tier = match settle(input, known.as_ref()) {
        Ok(tier) => tier,
        Err(message) => return Ok(Err(message)),
    };
    if let Some(known) = known {
        return Ok(Ok(known));
    }
    // Deux déclarations simultanées du même nom : l'index unique garde la première.
    sqlx::query(
        r#"INSERT INTO "District" ("id", "guildId", "name", "nameKey", "tier", "createdById", "createdAt",
                                   "updatedById", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6, ?7)
           ON CONFLICT ("guildId", "nameKey") DO NOTHING"#,
    )
    .bind(new_id())
    .bind(guild)
    .bind(&input.name)
    .bind(key(&input.name))
    .bind(tier)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    let saved =
        find(db, guild, &input.name).await?.ok_or_else(|| anyhow::anyhow!("district introuvable après ajout"))?;
    Ok(settle(input, Some(&saved)).map(|_| saved))
}

/// Résultat d'une correction du staff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Corrected {
    Updated(Named),
    /// Le nom corrigé est celui d'un autre district : bases et cibles y passent, le doublon disparaît.
    Merged {
        from: Named,
        into: Named,
    },
    NotFound,
}

/// Corrige le nom et le niveau d'un district (`name` déjà vérifié par `parse`). Sans niveau, il reste celui du
/// district corrigé, ou celui du district qui existait en cas de fusion.
pub async fn correct(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    name: &str,
    tier: Option<i64>,
    by: &str,
    now: DbTime,
) -> Result<Corrected> {
    let Some(current) = get(db, guild, id).await? else { return Ok(Corrected::NotFound) };
    let twin = find(db, guild, name).await?.filter(|other| other.id != current.id);
    let mut tx = db.begin().await?;
    let target = twin.as_ref().map_or(id, |twin| twin.id.as_str());
    let tier = tier.unwrap_or(twin.as_ref().unwrap_or(&current).tier);
    if twin.is_some() {
        for table in [r#""RaidBase""#, r#""Cible""#] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                r#"UPDATE {table} SET "districtId" = ? WHERE "guildId" = ? AND "districtId" = ?"#
            )))
            .bind(target)
            .bind(guild)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(r#"DELETE FROM "District" WHERE "guildId" = ? AND "id" = ?"#)
            .bind(guild)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        r#"UPDATE "District" SET "name" = ?, "nameKey" = ?, "tier" = ?, "updatedById" = ?, "updatedAt" = ?
           WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(name)
    .bind(key(name))
    .bind(tier)
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(target)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let saved = get(db, guild, target).await?.ok_or_else(|| anyhow::anyhow!("district {target} introuvable"))?;
    Ok(match twin {
        Some(_) => Corrected::Merged { from: current, into: saved },
        None => Corrected::Updated(saved),
    })
}

/// Résultat d'une suppression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Removed {
    Done(Named),
    /// Encore utilisé : on le corrige (ou le fusionne) plutôt que de perdre l'emplacement.
    InUse(Listed),
    NotFound,
}

/// Retire un district que plus rien n'utilise.
pub async fn remove(db: &SqlitePool, guild: &str, id: &str) -> Result<Removed> {
    let Some(listed) = list(db, guild).await?.into_iter().find(|entry| entry.district.id == id) else {
        return Ok(Removed::NotFound);
    };
    let done = sqlx::query(
        r#"DELETE FROM "District" AS d WHERE d."guildId" = ? AND d."id" = ?
               AND NOT EXISTS (SELECT 1 FROM "RaidBase" b WHERE b."guildId" = d."guildId" AND b."districtId" = d."id")
               AND NOT EXISTS (SELECT 1 FROM "Cible" c WHERE c."guildId" = d."guildId" AND c."districtId" = d."id")"#,
    )
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(if done.rows_affected() > 0 { Removed::Done(listed.district) } else { Removed::InUse(listed) })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("districts-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, 0, 0)
    }

    fn input(name: &str, tier: Option<i64>) -> Input {
        Input { name: name.to_owned(), tier }
    }

    #[tokio::test]
    async fn a_new_name_joins_the_server_list_with_its_tier_and_is_found_again_without_it() {
        let (db, dir) = temp_db().await;
        let rock = resolve(&db, "g1", &input("Fall Rock", Some(2)), "u1", at(10)).await.unwrap().unwrap();
        assert_eq!((rock.name.as_str(), rock.tier), ("Fall Rock", 2));
        let again = resolve(&db, "g1", &input("fall  rock", None), "u2", at(11)).await.unwrap().unwrap();
        assert_eq!(again, rock, "même district, niveau connu");
        let wrong = resolve(&db, "g1", &input("Fall Rock", Some(3)), "u2", at(11)).await.unwrap().unwrap_err();
        assert!(wrong.contains("district T2, pas T3"), "{wrong}");
        let unknown = resolve(&db, "g1", &input("Iron Gate", None), "u2", at(11)).await.unwrap().unwrap_err();
        assert!(unknown.contains("nouveau district"), "{unknown}");
        // Chaque serveur Discord tient son référentiel.
        assert_eq!(find(&db, "g2", "Fall Rock").await.unwrap(), None);
        let other = resolve(&db, "g2", &input("Fall Rock", Some(1)), "x", at(11)).await.unwrap().unwrap();
        assert_ne!(other.id, rock.id);
        let names: Vec<_> = list(&db, "g1").await.unwrap().into_iter().map(|l| l.district.label()).collect();
        assert_eq!(names, ["Fall Rock T2"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_staff_corrects_a_district_merges_a_typo_and_removes_only_unused_ones() {
        let (db, dir) = temp_db().await;
        let rock = resolve(&db, "g1", &input("Fall Rock", Some(2)), "u1", at(10)).await.unwrap().unwrap();
        let typo = resolve(&db, "g1", &input("Fall Rok", Some(3)), "u1", at(10)).await.unwrap().unwrap();
        let gate = resolve(&db, "g1", &input("Iron Gate", Some(1)), "u1", at(10)).await.unwrap().unwrap();
        // Une cible placée dans le district mal orthographié.
        sqlx::query(
            r#"INSERT INTO "Cible" ("id", "guildId", "name", "district", "colony", "districtId", "createdById",
                                    "createdAt", "updatedById", "updatedAt")
               VALUES ('c1', 'g1', 'Entrepôt', 0, 12, ?, 'u1', ?, 'u1', ?)"#,
        )
        .bind(&typo.id)
        .bind(at(10))
        .bind(at(10))
        .execute(&db)
        .await
        .unwrap();

        assert_eq!(correct(&db, "g2", &gate.id, "Iron Gate", Some(2), "x", at(11)).await.unwrap(), Corrected::NotFound);
        let Corrected::Updated(fixed) =
            correct(&db, "g1", &gate.id, "Iron Gates", Some(2), "lead", at(11)).await.unwrap()
        else {
            panic!("correction")
        };
        assert_eq!((fixed.id.as_str(), fixed.label().as_str()), (&*gate.id, "Iron Gates T2"));

        // Fusion sans niveau précisé : le district qui existait garde le sien (T2), pas celui du doublon (T3).
        let merged = correct(&db, "g1", &typo.id, "Fall Rock", None, "lead", at(12)).await.unwrap();
        assert_eq!(merged, Corrected::Merged { from: typo.clone(), into: rock.clone() });
        let listed = list(&db, "g1").await.unwrap();
        let rock_uses = listed.iter().find(|l| l.district.id == rock.id).map(|l| (l.bases, l.cibles));
        assert_eq!((listed.len(), rock_uses), (2, Some((0, 1))), "la cible a suivi la fusion");

        assert!(matches!(remove(&db, "g1", &rock.id).await.unwrap(), Removed::InUse(l) if l.cibles == 1));
        assert_eq!(remove(&db, "g2", &gate.id).await.unwrap(), Removed::NotFound);
        assert_eq!(remove(&db, "g1", &gate.id).await.unwrap(), Removed::Done(fixed));
        std::fs::remove_dir_all(dir).ok();
    }
}
