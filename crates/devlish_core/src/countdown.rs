//! Read-only production binding for the verified Countdown service call.
use rand::{seq::SliceRandom, Rng};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashSet, io::Read, time::Duration};
use url::Url;

const ORIGIN: &str = "https://countdown-prod.fly.dev";
const LIMIT: usize = 100;

#[derive(Deserialize)]
struct Record {
    id: u64,
    slug: String,
}

#[derive(Deserialize)]
struct Page {
    total: usize,
    videos: Vec<Record>,
}

fn video_url(prefix: &str, slug: &str) -> Result<Url, String> {
    if slug.is_empty() || matches!(slug, "." | "..") || slug.contains('/') {
        return Err("Countdown returned an invalid video slug".into());
    }
    let mut url = Url::parse(ORIGIN).unwrap();
    url.path_segments_mut()
        .unwrap()
        .extend(prefix.split('/'))
        .push(slug);
    Ok(url)
}

pub(super) fn random_short(token: &str, workspace: Option<&str>) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    select(&mut rand::thread_rng(), |mut url| {
        if let Some(workspace) = workspace {
            url.query_pairs_mut().append_pair("workspace", workspace);
        }
        let response = agent
            .get(url.as_str())
            .set("Accept", "application/json")
            .set("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(code, _) => format!("Countdown returned HTTP {code}"),
                _ => "Countdown connection failed".into(),
            })?;
        if response.status() != 200 {
            return Err(format!("Unexpected Countdown HTTP {}", response.status()));
        }
        const MAX: u64 = 16 * 1024 * 1024;
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Could not read Countdown response")?;
        if bytes.len() as u64 > MAX {
            return Err("Countdown response too large".into());
        }
        serde_json::from_slice(&bytes).map_err(|_| "Invalid Countdown JSON".into())
    })
}

fn select(
    rng: &mut impl Rng,
    mut get: impl FnMut(Url) -> Result<Value, String>,
) -> Result<Value, String> {
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut total = None;
    loop {
        let offset = records.len();
        if offset > 1_000_000 {
            return Err("Countdown offset limit exceeded".into());
        }
        let mut url = Url::parse(&format!("{ORIGIN}/api/videos")).unwrap();
        url.query_pairs_mut()
            .append_pair("limit", &LIMIT.to_string())
            .append_pair("offset", &offset.to_string());
        let page: Page =
            serde_json::from_value(get(url)?).map_err(|_| "Invalid Countdown video list")?;
        if total.replace(page.total).is_some_and(|n| n != page.total)
            || page.videos.len() > LIMIT
            || offset + page.videos.len() > page.total
            || (page.videos.is_empty() && offset < page.total)
            || page.videos.iter().any(|v| !seen.insert(v.id))
        {
            return Err("Inconsistent Countdown pagination; retry the selection".into());
        }
        records.extend(page.videos);
        if records.len() == page.total {
            break;
        }
    }
    records.shuffle(rng);
    for record in records {
        let mut url = video_url("api/videos", &record.slug)?;
        url.query_pairs_mut()
            .append_pair("video_id", &record.id.to_string());
        let detail = get(url)?;
        if detail["id"].as_u64() != Some(record.id) {
            return Err("Mismatched Countdown video ID".into());
        }
        match detail.get("writing_mode") {
            Some(Value::Null) => continue,
            Some(v) if v == "long" => continue,
            Some(v) if v == "short" => (),
            _ => return Err("Countdown returned an unknown or missing writing mode".into()),
        }
        let title = detail["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Missing Countdown title")?;
        let slug = detail["slug"].as_str().ok_or("Missing Countdown slug")?;
        return Ok(
            json!({"id": record.id, "title": title, "link": video_url("videos", slug)?.as_str(),
            "writing_mode":"short", "subtype": detail["subtype"], "runtime":detail["runtime"],
            "status":detail["status"], "batch":detail["batch"], "hook":detail["hook"]}),
        );
    }
    Err("No short-format videos in this Countdown workspace".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};
    #[test]
    fn selects_each_eligible_id_including_later_pages() {
        let mut winners = HashSet::new();
        for seed in 0..32 {
            let mut offsets = Vec::new();
            let value = select(&mut StdRng::seed_from_u64(seed), |url| {
                if url.path() == "/api/videos" {
                    let offset = url.query_pairs().find(|(k,_)| k == "offset").unwrap().1.to_string();
                    offsets.push(offset.clone());
                    let ids = if offset == "0" { vec![1,2] } else { vec![3,4] };
                    return Ok(json!({"total":4,"videos":ids.iter().map(|id|json!({"id":id,"slug":"same-slug"})).collect::<Vec<_>>()}));
                }
                let id: u64 = url.query_pairs().find(|(k,_)| k == "video_id").unwrap().1.parse().unwrap();
                Ok(json!({"id":id,"slug":"fresh-slug","title":"Test","runtime":"short","writing_mode":match id {1=>None,2=>Some("long"),_=>Some("short")}}))
            }).unwrap();
            assert_eq!(offsets, ["0", "2"]);
            assert_eq!(
                value["link"],
                "https://countdown-prod.fly.dev/videos/fresh-slug"
            );
            winners.insert(value["id"].as_u64().unwrap());
        }
        assert_eq!(winners, HashSet::from([3, 4]));
    }

    #[test]
    fn rejects_incomplete_repeated_and_failed_pages() {
        for next in [
            Ok(json!({"total":2,"videos":[]})),
            Ok(json!({"total":2,"videos":[{"id":1,"slug":"one"}]})),
            Err("HTTP 401".into()),
        ] {
            let mut pages = [
                Ok(json!({"total":2,"videos":[{"id":1,"slug":"one"}]})),
                next,
            ]
            .into_iter();
            assert!(select(&mut rand::thread_rng(), |_| pages.next().unwrap()).is_err());
        }
    }

    #[test]
    fn handles_empty_and_unavailable_format() {
        assert!(select(&mut rand::thread_rng(), |_| Ok(
            json!({"total":0,"videos":[]})
        ))
        .unwrap_err()
        .contains("No short"));
        let mut pages = [
            json!({"total":1,"videos":[{"id":8,"slug":"eight"}]}),
            json!({"id":8,"runtime":"short"}),
        ]
        .into_iter();
        assert!(
            select(&mut rand::thread_rng(), |_| Ok(pages.next().unwrap()))
                .unwrap_err()
                .contains("writing mode")
        );
    }

    #[test]
    #[ignore = "requires a production Countdown credential and network"]
    fn production_read() {
        let source = super::super::CredentialStore::verified().unwrap();
        let token = source
            .resolve("COUNTDOWN_CODEX_TOKEN")
            .or_else(|| source.resolve("COUNTDOWN_API_TOKEN"))
            .expect("Countdown token");
        let short = random_short(&token, source.resolve("COUNTDOWN_WORKSPACE").as_deref()).unwrap();
        assert_eq!(short["writing_mode"], "short");
        println!(
            "{}",
            json!({"id":short["id"],"title":short["title"],"link":short["link"]})
        );
    }
}
