// SPDX-License-Identifier: GPL-3.0-only
//! The rows the bridge's `JsonListModel` shows: one JSON object per item, keyed by `id`. Phase 0
//! defines the shapes; the Web API client fills them in Phase 2.

use serde::{Deserialize, Serialize};

/// A row of a list (search results, playlists, library): its `id` is what the model keys on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRow {
    pub id: String,
    pub title: String,
    /// Every artist, joined with ", " for a subtitle.
    pub artists: String,
    pub album: String,
    /// Seconds.
    pub duration: u32,
    /// Whether it is in the encrypted offline store (Full).
    pub offline: bool,
}

impl TrackRow {
    /// The row as the model takes it: `artists` is the subtitle the UI shows.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "title": self.title,
            "artists": self.artists,
            "album": self.album,
            "duration": self.duration,
            "offline": self.offline,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_keeps_its_fields() {
        let row = TrackRow {
            id: "4uLU6hMCjMI75M1A2tKUQC".into(),
            title: "Song".into(),
            artists: "Artist".into(),
            album: "Album".into(),
            duration: 214,
            offline: false,
        };
        let json = row.to_json();
        assert_eq!(json["id"], serde_json::json!("4uLU6hMCjMI75M1A2tKUQC"));
        assert_eq!(json["duration"], serde_json::json!(214));
        assert_eq!(json["offline"], serde_json::json!(false));
        let again: TrackRow = serde_json::from_value(json).expect("back");
        assert_eq!(again, row);
    }
}
