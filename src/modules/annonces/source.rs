//! Annonces du jeu sur Steam : `ISteamNews/GetNewsForApp`, API publique sans
//! clé. Le filtre `feeds` écarte les articles de presse (voir
//! `docs/recherche-rob-run.md`) ; les annonces sont en anglais.

use super::FETCH_COUNT;
use crate::util::{http, time::DbTime};
use anyhow::{Context as _, Result};
use serde::Deserialize;
use std::time::Duration;

const URL: &str = "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/";
const FEED: &str = "steam_community_announcements";
const TIMEOUT: Duration = Duration::from_secs(15);
/// Taille gardée d'une annonce (octets) : de quoi lire la plus longue patch note,
/// sans laisser une annonce démesurée peser sur la base et le rendu.
pub const CONTENTS_MAX: usize = 100_000;

/// Coupe à `CONTENTS_MAX` octets, sur une frontière de caractère.
fn cap(mut text: String) -> String {
    if text.len() > CONTENTS_MAX {
        let mut end = CONTENTS_MAX;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// Une annonce telle que Steam la donne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Identifiant Steam de l'annonce : clé anti-doublon.
    pub gid: String,
    pub title: String,
    pub url: String,
    pub author: String,
    /// BBCode Steam.
    pub contents: String,
    pub published_at: DbTime,
}

#[derive(Deserialize)]
struct Envelope {
    appnews: News,
}

#[derive(Deserialize)]
struct News {
    #[serde(default)]
    newsitems: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawItem {
    gid: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    contents: String,
    #[serde(default)]
    feedname: String,
    date: i64,
}

pub fn parse(body: &str) -> Result<Vec<Item>> {
    let envelope: Envelope = serde_json::from_str(body).context("réponse de Steam illisible")?;
    Ok(envelope
        .appnews
        .newsitems
        .into_iter()
        .filter(|raw| raw.feedname == FEED && !raw.gid.trim().is_empty())
        .filter_map(|raw| {
            Some(Item {
                published_at: DbTime(jiff::Timestamp::from_second(raw.date).ok()?),
                gid: raw.gid,
                title: raw.title,
                url: raw.url,
                author: raw.author,
                contents: cap(raw.contents),
            })
        })
        .collect())
}

/// Dernières annonces du jeu `app_id`.
pub async fn fetch(app_id: &str) -> Result<Vec<Item>> {
    let body = http::client()
        .get(URL)
        .query(&[
            ("appid", app_id),
            ("count", &FETCH_COUNT.to_string()),
            ("maxlength", "0"),
            ("feeds", FEED),
            ("format", "json"),
        ])
        .timeout(TIMEOUT)
        .send()
        .await
        .context("Steam injoignable")?
        .error_for_status()
        .context("Steam a refusé la requête des annonces")?
        .text()
        .await?;
    parse(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Réponse réelle de Steam, raccourcie : une annonce, un article de presse.
    const BODY: &str = r#"{"appnews":{"appid":4262460,"newsitems":[
        {"gid":"5123","title":"Patch 0.3.2","url":"https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5123",
         "is_external_url":true,"author":"Kefir","contents":"[h2]Fixes[/h2]","feedlabel":"Community Announcements",
         "date":1764957600,"feedname":"steam_community_announcements","feed_type":1,"appid":4262460,"tags":["patchnotes"]},
        {"gid":"5100","title":"Review","url":"https://press.example/review","is_external_url":true,"author":"Press",
         "contents":"Great game","feedlabel":"Press","date":1764900000,"feedname":"press","feed_type":0,"appid":4262460}
        ],"count":2}}"#;

    #[test]
    fn steam_news_are_read_and_press_articles_left_out() {
        let items = parse(BODY).unwrap();
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!((item.gid.as_str(), item.title.as_str(), item.author.as_str()), ("5123", "Patch 0.3.2", "Kefir"));
        assert_eq!(item.contents, "[h2]Fixes[/h2]");
        assert_eq!(item.published_at.unix(), 1_764_957_600);
        assert!(parse(r#"{"appnews":{"appid":1}}"#).unwrap().is_empty());
        assert!(parse("<html>").is_err());
    }

    #[test]
    fn a_huge_announcement_is_capped() {
        let body = BODY.replace("[h2]Fixes[/h2]", &"é".repeat(CONTENTS_MAX));
        let contents = &parse(&body).unwrap()[0].contents;
        assert!(contents.len() <= CONTENTS_MAX && contents.ends_with('é'));
    }
}
