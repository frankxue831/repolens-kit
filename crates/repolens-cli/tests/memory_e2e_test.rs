//! End-to-end checks of the "typed, decaying memory" claim, driven over
//! JSON-RPC against a real `repolens mcp` process.
//!
//! How it works today (see crates/repolens-memory/src/decay.rs and
//! crates/repolens-app/src/grounding.rs):
//! - Decay is time-based: importance *= 0.5^(whole_days_since_last_access/30)
//!   (30-day half-life), with floors (access count, Confirmed grounding) and
//!   multipliers (supersedes 0.5, contradicts-edge 0.25, Contradicted
//!   grounding 0.5). It runs lazily on recall_longterm / get_summary when the
//!   last run is over an hour old. Faded nodes remain in the store.
//! - recall_longterm ranks by keyword_score * importance.
//! - Grounding is presence-only: an anchor is Confirmed when its file path
//!   (or qualified symbol) exists in the latest scan pack, Contradicted when
//!   it is missing. Saved file hashes are compared with the recall pack to
//!   report content changes separately, without judging the memory's claim.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_repolens")
}

struct Mcp {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl Mcp {
    /// Start `repolens mcp` in `cwd`, optionally pinning the memory clock.
    fn start(cwd: &Path, clock: Option<&str>) -> Self {
        let mut cmd = Command::new(bin());
        cmd.arg("mcp")
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        match clock {
            Some(t) => cmd.env("REPOLENS_CLOCK_OVERRIDE", t),
            None => cmd.env_remove("REPOLENS_CLOCK_OVERRIDE"),
        };
        let mut child = cmd.spawn().expect("spawn repolens mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut m = Mcp {
            child,
            stdin,
            stdout,
            next_id: 1,
        };
        m.request(
            "initialize",
            serde_json::json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "memory-e2e", "version": "0"}
            }),
        );
        m.send(serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        m
    }

    fn send(&mut self, v: serde_json::Value) {
        writeln!(self.stdin, "{v}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
        );
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "server closed"
            );
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) {
                if v.get("id") == Some(&serde_json::json!(id)) {
                    return v;
                }
            }
        }
    }

    fn call_envelope(&mut self, tool: &str, args: serde_json::Value) -> serde_json::Value {
        let resp = self.request(
            "tools/call",
            serde_json::json!({"name": tool, "arguments": args}),
        );
        assert!(resp.get("error").is_none(), "JSON-RPC error: {resp}");
        assert_ne!(resp["result"]["isError"], serde_json::json!(true), "{resp}");
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    }

    /// Call a tool and return the envelope's `data` object.
    fn call(&mut self, tool: &str, args: serde_json::Value) -> serde_json::Value {
        let v = self.call_envelope(tool, args);
        v.get("data").cloned().unwrap_or(v)
    }

    fn memorize(&mut self, content: &str, anchors: &[&str]) -> String {
        let d = self.call(
            "memorize_insight",
            serde_json::json!({"content": content, "type": "DECISION", "importance": 0.5, "anchors": anchors}),
        );
        assert_eq!(d["status"], "created", "{d}");
        d["id"].as_str().unwrap().to_string()
    }

    fn recall(&mut self, query: &str) -> Vec<serde_json::Value> {
        self.call("recall_longterm", serde_json::json!({"query": query}))["results"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write_repo(root: &Path) {
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status()
        .unwrap()
        .success());
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "pub mod auth;\npub mod cache;\n").unwrap();
    fs::write(
        root.join("src/auth.rs"),
        "pub fn token_ttl_secs() -> u64 { 3600 }\n",
    )
    .unwrap();
    fs::write(root.join("src/cache.rs"), "pub fn size() -> usize { 64 }\n").unwrap();
}

fn scan(root: &Path) {
    let out = Command::new(bin())
        .args(["scan", "--root", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn find<'a>(results: &'a [serde_json::Value], id: &str) -> Option<&'a serde_json::Value> {
    results.iter().find(|r| r["id"] == id)
}

const T0: &str = "2026-01-01T00:00:00Z";
const T60: &str = "2026-03-02T00:00:00Z"; // T0 + 60 days

#[test]
fn simulated_summary_uses_pinned_time_without_writing_decay_or_grounding() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    scan(root);
    let id = Mcp::start(root, Some(T0)).memorize("auth token lifetime", &["src/auth.rs"]);
    let path = root.join(".repolens/memory/memory.json");
    let mut mcp = Mcp::start(root, Some(T60));
    // Start without a grounding snapshot. After two half-lives the saved
    // importance of 0.5 becomes 0.125. A recent decay skips that step but
    // still selects the note, exercising the separate grounding write-back.
    for (last_run, expected) in [(None, 0.125), (Some(T60), 0.5)] {
        let mut graph: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        graph["lastDecayRun"] = serde_json::json!(last_run);
        let before = serde_json::to_vec(&graph).unwrap();
        fs::write(&path, &before).unwrap();
        let summary = mcp.call("get_summary", serde_json::json!({"detail": "standard"}));
        let insight = &summary["memoryInsights"][0];
        assert_eq!(insight["id"], id, "{summary}");
        assert_eq!(insight["importance"], expected);
        assert_eq!(insight["groundingStatus"], "CONFIRMED");
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

/// (a) Clock-forward: a memory stored 60 days earlier ranks below an
/// otherwise identical fresh one, with importance cut to 1/4 (two half-lives).
#[test]
fn older_memory_ranks_lower_after_clock_moves_forward() {
    let dir = tempfile::tempdir().unwrap();
    write_repo(dir.path());

    let old_id = Mcp::start(dir.path(), Some(T0)).memorize("token rotation policy alpha", &[]);
    let new_id = Mcp::start(dir.path(), Some(T60)).memorize("token rotation policy beta", &[]);

    let results = Mcp::start(dir.path(), Some(T60)).recall("token rotation policy");
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0]["id"], new_id, "fresh memory should rank first");
    assert_eq!(results[1]["id"], old_id);
    let imp = |r: &serde_json::Value| r["importance"].as_f64().unwrap();
    assert!((imp(&results[0]) - 0.5).abs() < 1e-3, "{results:?}");
    assert!((imp(&results[1]) - 0.125).abs() < 1e-3, "{results:?}");
    assert!(results[0]["score"].as_f64() > results[1]["score"].as_f64());
}

/// (b) Grounding + forget, as it works today: Confirmed while the anchored
/// file exists, Contradicted once it is deleted and the repo is rescanned;
/// forget_insight removes a memory for good.
#[test]
fn grounding_contradicted_on_deleted_anchor_and_forget_removes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    scan(root);

    let mut mcp = Mcp::start(root, None);
    let grounded = mcp.memorize("auth tokens expire after one hour", &["src/auth.rs"]);
    let cache = mcp.memorize("auth cache holds 64 entries", &[]);
    let style = mcp.memorize("auth errors use thiserror", &[]);

    let r = mcp.recall("auth");
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(find(&r, &grounded).unwrap()["groundingStatus"], "CONFIRMED");
    assert_eq!(find(&r, &cache).unwrap()["groundingStatus"], "UNCHECKED");
    drop(mcp);

    // Delete the anchored file. Without a rescan the pack still has it.
    fs::remove_file(root.join("src/auth.rs")).unwrap();
    fs::write(root.join("src/lib.rs"), "pub mod cache;\n").unwrap();
    let mut mcp = Mcp::start(root, None);
    let r = mcp.recall("auth");
    assert_eq!(
        find(&r, &grounded).unwrap()["groundingStatus"],
        "CONFIRMED",
        "grounding reads the last scan pack, not the live tree"
    );
    drop(mcp);

    scan(root);
    let mut mcp = Mcp::start(root, None);
    let r = mcp.recall("auth");
    let g = find(&r, &grounded).unwrap();
    assert_eq!(g["groundingStatus"], "CONTRADICTED", "{g}");
    assert_eq!(g["missingAnchors"], serde_json::json!(["src/auth.rs"]));

    // forget_insight: dry run first, then confirm.
    let dry = mcp.call("forget_insight", serde_json::json!({"id": style}));
    assert_eq!(dry["status"], "dry_run", "{dry}");
    assert!(find(&mcp.recall("auth"), &style).is_some());
    let del = mcp.call(
        "forget_insight",
        serde_json::json!({"id": style, "confirm": true}),
    );
    assert_eq!(del["status"], "deleted", "{del}");
    let r = mcp.recall("auth");
    assert!(
        find(&r, &style).is_none(),
        "forgotten memory still recalled"
    );
    assert_eq!(r.len(), 2);
    let raw = fs::read_to_string(root.join(".repolens/memory/memory.json")).unwrap();
    assert!(!raw.contains(&style), "forgotten id still in memory.json");
}

#[test]
fn forget_reports_confirmed_misses_without_writing() {
    use serde_json::json;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    let mut mcp = Mcp::start(root, None);

    let dry = mcp.call("forget_insight", json!({"query": "quasar"}));
    assert_eq!(dry, json!({"status": "dry_run", "matches": []}));
    assert!(!root.join(".repolens").exists());

    mcp.memorize("sample note", &[]);
    let store = root.join(".repolens/memory");
    let graph = store.join("memory.json");
    let before = fs::read(&graph).unwrap();
    // An initial miss must not acquire the lock, even with a populated store.
    let lock = store.join("memory.lock");
    fs::remove_file(&lock).unwrap();

    for (args, message) in [
        (
            json!({"id": "absent-id", "query": "sample", "confirm": true}),
            "No memory with id absent-id. Nothing was deleted.",
        ),
        (
            json!({"id": "  ", "query": "quasar", "confirm": true}),
            "No memories matched query 'quasar'. Nothing was deleted.",
        ),
    ] {
        let result = mcp.call_envelope("forget_insight", args);
        let data = &result["data"];
        assert_eq!(data["status"], "not_found");
        assert_eq!(data["message"], message);
        assert_eq!(data["removedCount"], 0);
        assert_eq!(data["removedIds"], json!([]));
        assert_eq!(result["knowledgeLayer"], "interpretation");
        assert_eq!(result["confidence"], "variable");
        assert_eq!(result["evidenceGrade"], "unaudited");
        assert_eq!(
            result["provenance"],
            json!({"type": "memoryStore", "source": "memory.json"})
        );
        assert_eq!(fs::read(&graph).unwrap(), before);
        assert!(!lock.exists());
    }
}

/// Scan a distinct pack so a running MCP process must refresh its cached index.
/// Full scans isolate recall behavior; the incremental test uses a real Git repo.
fn scan_pack(root: &Path, full: bool) -> String {
    let session = root.join(".repolens/session.json");
    let previous = fs::read_to_string(&session).ok().map(|raw| {
        serde_json::from_str::<serde_json::Value>(&raw).unwrap()["activePackPath"].clone()
    });
    if previous.is_some() {
        // Pack directory names have second precision.
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    let mut cmd = Command::new(bin());
    cmd.args(["scan", "--root", root.to_str().unwrap()]);
    if full {
        cmd.arg("--full");
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let mode = if full { "full" } else { "incremental" };
    assert!(
        String::from_utf8_lossy(&out.stdout).contains(&format!("Scan complete ({mode})")),
        "{out:?}"
    );
    let current: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(session).unwrap()).unwrap();
    if let Some(previous) = previous {
        assert_ne!(current["activePackPath"], previous);
    }
    let path = Path::new(current["activePackPath"].as_str().unwrap());
    assert!(path.join("manifest.json").is_file());
    path.file_name().unwrap().to_str().unwrap().to_string()
}

fn recall_in_pack(mcp: &mut Mcp, pack: &str) -> serde_json::Value {
    let envelope = mcp.call_envelope("recall_longterm", serde_json::json!({"query": "auth"}));
    assert_eq!(
        envelope["knowledgeLayer"],
        serde_json::json!(["interpretation", "observation"])
    );
    assert_eq!(envelope["confidence"], "variable");
    assert_eq!(envelope["evidenceGrade"], "unaudited");
    let ids: Vec<_> = envelope["data"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["id"].clone())
        .collect();
    assert_eq!(
        envelope["provenance"],
        serde_json::json!([
            {"type": "memoryStore", "source": "memory.json", "nodeIds": ids},
            {"type": "packExtraction", "packId": pack, "source": "grounding"}
        ])
    );
    envelope
}

fn assert_hit<'a>(
    envelope: &'a serde_json::Value,
    id: &str,
    status: &str,
    found: &[&str],
    missing: &[&str],
    changed: &[&str],
) -> &'a serde_json::Value {
    let hit = find(envelope["data"]["results"].as_array().unwrap(), id).unwrap();
    assert_eq!(hit["groundingStatus"], status, "{hit}");
    assert_eq!(hit["foundAnchors"], serde_json::json!(found), "{hit}");
    assert_eq!(hit["missingAnchors"], serde_json::json!(missing), "{hit}");
    // get() distinguishes a missing field from null; neither is an empty array.
    assert_eq!(
        hit.get("changedAnchors"),
        Some(&serde_json::json!(changed)),
        "changedAnchors must be a string array on each result: {hit}"
    );
    hit
}

/// Content drift is a per-memory warning, not a contradiction. Keep one MCP
/// process alive across rescans and check the exact pack used by every recall.
#[test]
fn edited_anchors_are_reported_per_memory_until_reverted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    let original = fs::read(root.join("src/auth.rs")).unwrap();
    let pack = scan_pack(root, true);

    let mut mcp = Mcp::start(root, None);
    let grounded = mcp.memorize(
        "auth tokens expire after one hour",
        &["src/auth.rs", "src/cache.rs"],
    );
    let cache = mcp.memorize("auth cache holds 64 entries", &["src/cache.rs"]);
    let before = recall_in_pack(&mut mcp, &pack);
    assert_eq!(before["data"]["total"], 2);
    eprintln!("unchanged stdio envelope: {before}");

    fs::write(
        root.join("src/auth.rs"),
        "pub fn token_ttl_secs() -> u64 { 86400 }\n",
    )
    .unwrap();
    let pack = scan_pack(root, true);
    let edited = recall_in_pack(&mut mcp, &pack);
    eprintln!("edited stdio envelope: {edited}");
    assert_eq!(edited["data"]["total"], 2);
    assert_hit(
        &edited,
        &grounded,
        "CONFIRMED",
        &["src/auth.rs", "src/cache.rs"],
        &[],
        &["src/auth.rs"],
    );
    assert_hit(&edited, &cache, "CONFIRMED", &["src/cache.rs"], &[], &[]);

    // Also require [] before any edit, rather than accepting a missing/null key.
    assert_hit(
        &before,
        &grounded,
        "CONFIRMED",
        &["src/auth.rs", "src/cache.rs"],
        &[],
        &[],
    );
    assert_hit(&before, &cache, "CONFIRMED", &["src/cache.rs"], &[], &[]);
    assert_eq!(
        before["data"]["results"].as_array().unwrap().clone(),
        edited["data"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| {
                let mut hit = hit.clone();
                hit["changedAnchors"] = serde_json::json!([]);
                hit
            })
            .collect::<Vec<_>>(),
        "content warnings must preserve existing fields, scores and result order"
    );

    fs::write(root.join("src/auth.rs"), original).unwrap();
    let pack = scan_pack(root, true);
    let reverted = recall_in_pack(&mut mcp, &pack);
    assert_hit(
        &reverted,
        &grounded,
        "CONFIRMED",
        &["src/auth.rs", "src/cache.rs"],
        &[],
        &[],
    );
    assert_hit(&reverted, &cache, "CONFIRMED", &["src/cache.rs"], &[], &[]);

    fs::remove_file(root.join("src/auth.rs")).unwrap();
    fs::write(root.join("src/lib.rs"), "pub mod cache;\n").unwrap();
    let pack = scan_pack(root, true);
    let deleted = recall_in_pack(&mut mcp, &pack);
    assert_hit(
        &deleted,
        &grounded,
        "CONTRADICTED",
        &["src/cache.rs"],
        &["src/auth.rs"],
        &[],
    );
    assert_hit(&deleted, &cache, "CONFIRMED", &["src/cache.rs"], &[], &[]);
}

#[test]
fn recall_without_saved_hashes_or_a_pack_reports_no_changes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    scan_pack(root, true);
    let mut mcp = Mcp::start(root, None);
    let legacy = mcp.memorize("auth legacy note", &["src/auth.rs"]);
    let hashed = mcp.memorize("auth hashed note", &["src/auth.rs"]);

    // Simulate a legacy note in this disposable fixture, preserving the other
    // note's saved hash for the later no-pack check.
    let store = root.join(".repolens/memory/memory.json");
    let mut graph: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&store).unwrap()).unwrap();
    let node = graph["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["id"] == legacy)
        .unwrap();
    assert!(node
        .as_object_mut()
        .unwrap()
        .remove("anchorSha256")
        .is_some());
    fs::write(&store, serde_json::to_vec(&graph).unwrap()).unwrap();
    fs::write(root.join("src/auth.rs"), "pub fn edited() {}\n").unwrap();
    let pack = scan_pack(root, true);
    let envelope = recall_in_pack(&mut mcp, &pack);
    assert_hit(&envelope, &legacy, "CONFIRMED", &["src/auth.rs"], &[], &[]);
    assert_hit(
        &envelope,
        &hashed,
        "CONFIRMED",
        &["src/auth.rs"],
        &[],
        &["src/auth.rs"],
    );

    for entry in fs::read_dir(root.join(".repolens")).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with("pack-") {
            fs::remove_dir_all(entry.path()).unwrap();
        }
    }
    fs::remove_file(root.join(".repolens/session.json")).unwrap();
    assert!(root.join("src/auth.rs").is_file());
    let envelope = mcp.call_envelope("recall_longterm", serde_json::json!({"query": "auth"}));
    assert_eq!(envelope["knowledgeLayer"], "interpretation");
    assert_eq!(envelope["confidence"], "variable");
    assert_eq!(envelope["evidenceGrade"], "unaudited");
    assert_eq!(envelope["provenance"]["type"], "memoryStore");
    for id in [&legacy, &hashed] {
        assert_hit(&envelope, id, "UNVERIFIABLE", &[], &[], &[]);
    }
}

#[test]
fn edited_anchor_is_reported_after_normal_incremental_rescan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    fs::write(root.join(".gitignore"), ".repolens/\n").unwrap();
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec![
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-qm",
            "synthetic baseline",
        ],
    ] {
        let out = Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }
    let pack = scan_pack(root, true);
    let mut mcp = Mcp::start(root, None);
    let id = mcp.memorize("auth incremental note", &["src/auth.rs"]);
    assert_hit(
        &recall_in_pack(&mut mcp, &pack),
        &id,
        "CONFIRMED",
        &["src/auth.rs"],
        &[],
        &[],
    );
    fs::write(root.join("src/auth.rs"), "pub fn edited() {}\n").unwrap();
    let pack = scan_pack(root, false);
    assert_hit(
        &recall_in_pack(&mut mcp, &pack),
        &id,
        "CONFIRMED",
        &["src/auth.rs"],
        &[],
        &["src/auth.rs"],
    );
}

fn cli(root: &Path, args: &[&str]) -> String {
    let out = Command::new(bin())
        .current_dir(root)
        .args(args)
        .env_remove("REPOLENS_CLOCK_OVERRIDE")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// Both anchors resolve so compact/standard summaries cannot hide a broken
/// cutoff filter. The older note is due for decay but hasn't run it yet.
fn linked_notes(root: &Path) -> (String, String) {
    write_repo(root);
    scan(root);
    let old = Mcp::start(root, Some("2000-01-01T00:00:00Z"))
        .memorize("rollout archived", &["src/auth.rs"]);
    let current = Mcp::start(root, None).call(
        "memorize_insight",
        serde_json::json!({
            "content": "rollout current", "type": "DECISION",
            "anchors": ["src/auth.rs"], "supersedes": old
        }),
    );
    (old, current["id"].as_str().unwrap().to_owned())
}

#[test]
fn faded_notes_survive_live_recall_and_all_summary_tiers() {
    use repolens_memory::store::MemoryStore;
    use serde_json::json;

    // Give each writer its own graph. The second call must still filter
    // results while lazy decay skips the recently processed graph.
    for path in ["cli", "mcp", "compact", "standard", "full"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (old, current) = linked_notes(root);
        let before = MemoryStore::load(root).unwrap();
        assert_eq!(before.edges.len(), 1);
        let mut mcp = Mcp::start(root, None);
        for _ in 0..2 {
            match path {
                "cli" => {
                    let out = cli(root, &["memory", "recall", "rollout"]);
                    assert!(
                        out.contains("rollout current") && out.contains("hidden"),
                        "{out}"
                    );
                    assert!(!out.contains("rollout archived"), "{out}");
                }
                "mcp" => {
                    let data = mcp.call(
                        "recall_longterm",
                        json!({"query": "rollout", "minImportance": 0.0}),
                    );
                    assert_eq!(data["total"], 1, "{data}");
                    assert_eq!(data["results"][0]["id"], current);
                }
                detail => {
                    let data = mcp.call("get_summary", json!({"root": root, "detail": detail}));
                    let insights = data["memoryInsights"].as_array().unwrap();
                    assert_eq!(insights.len(), 1, "{path}: {insights:?}");
                    assert_eq!(insights[0]["id"], current);
                }
            }
        }
        let after = MemoryStore::load(root).unwrap();
        assert_eq!(after.edges, before.edges, "{path}");
        assert_eq!(after.nodes.len(), 2, "{path}");
        let hidden = after.nodes.iter().find(|n| n.id == old).unwrap();
        assert_eq!(hidden.content, "rollout archived");
        assert_eq!(hidden.access_count, 0);
        assert!(hidden.last_grounded_at.is_none());
        let listed = cli(root, &["memory", "list"]);
        assert!(listed.contains(&old) && listed.contains("rollout archived"));
    }
}

#[test]
fn faded_notes_stay_out_of_briefs_and_query_deletion_even_before_recall() {
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (old, current) = linked_notes(root);
    let graph = root.join(".repolens/memory/memory.json");
    let before = fs::read(&graph).unwrap();
    let brief = cli(root, &["brief", "--stdout", "--task", "rollout"]);
    assert!(brief.contains("rollout current"), "{brief}");
    assert!(!brief.contains("rollout archived"), "{brief}");
    let mut mcp = Mcp::start(root, None);
    let dry = mcp.call("forget_insight", json!({"query": "rollout"}));
    assert_eq!(dry["matches"].as_array().unwrap().len(), 1, "{dry}");
    assert_eq!(dry["matches"][0]["id"], current);
    let miss = mcp.call(
        "forget_insight",
        json!({"query": "archived", "confirm": true}),
    );
    assert_eq!(miss["status"], "not_found", "{miss}");
    assert_eq!(fs::read(&graph).unwrap(), before);
    let deleted = mcp.call(
        "forget_insight",
        json!({"query": "rollout", "confirm": true}),
    );
    assert_eq!(deleted["removedIds"], json!([current]));
    assert!(cli(root, &["memory", "list"]).contains(&old));
}

#[test]
fn faded_notes_require_confirmed_id_deletion() {
    use repolens_memory::store::MemoryStore;
    use serde_json::json;
    for via_cli in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (old, current) = linked_notes(root);
        let mut mcp = Mcp::start(root, None);
        assert!(mcp.recall("archived").is_empty());
        let graph = root.join(".repolens/memory/memory.json");
        let before = fs::read(&graph).unwrap();
        if via_cli {
            assert!(cli(root, &["memory", "forget", &old]).contains(&old));
            assert_eq!(fs::read(&graph).unwrap(), before);
            cli(root, &["memory", "forget", &old, "--yes"]);
        } else {
            let dry = mcp.call("forget_insight", json!({"id": old}));
            assert_eq!(dry["matches"][0]["id"], old);
            assert_eq!(fs::read(&graph).unwrap(), before);
            let deleted = mcp.call("forget_insight", json!({"id": old, "confirm": true}));
            assert_eq!(deleted["removedIds"], json!([old]));
        }
        let after = MemoryStore::load(root).unwrap();
        assert_eq!(after.nodes.len(), 1);
        assert_eq!(after.nodes[0].id, current);
        assert!(after.edges.is_empty());
    }
}

#[test]
fn faded_notes_remain_safe_from_query_deletion_after_regrounding() {
    use repolens_core::model::memory::GroundingStatus;
    use repolens_memory::store::MemoryStore;
    use serde_json::json;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (old, _) = linked_notes(root);
    let mut mcp = Mcp::start(root, None);
    assert!(mcp.recall("archived").is_empty());

    // A subsequent scan can confirm the anchor. Make the next decay due
    // without waiting an hour. Its preview would raise the importance floor.
    scan(root);
    {
        let mut guard = MemoryStore::lock(root).unwrap();
        let note = guard.graph().nodes.iter().find(|n| n.id == old).unwrap();
        assert_eq!(note.last_grounding, Some(GroundingStatus::Confirmed));
        assert!(note.importance < 0.05);
        guard.graph_mut().last_decay_run = None;
        guard.save().unwrap();
    }
    let graph = root.join(".repolens/memory/memory.json");
    let before = fs::read(&graph).unwrap();
    let dry = mcp.call("forget_insight", json!({"query": "archived"}));
    assert_eq!(dry["matches"], json!([]));
    let result = mcp.call(
        "forget_insight",
        json!({"query": "archived", "confirm": true}),
    );
    assert_eq!(result["status"], "not_found");
    assert_eq!(fs::read(&graph).unwrap(), before);
}

#[test]
fn faded_notes_hidden_by_simulated_grounding_require_id_deletion() {
    use serde_json::json;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_repo(root);
    scan(root);
    let old = Mcp::start(root, Some(T0)).memorize("archived rollout", &["src/missing.rs"]);
    let graph = root.join(".repolens/memory/memory.json");
    let before = fs::read(&graph).unwrap();

    // At 90 days, 0.5 decays to 0.0625. The missing anchor brings it
    // below the cutoff only when using the current pack in the simulation.
    let t90 = "2026-04-01T00:00:00Z";
    let mut mcp = Mcp::start(root, Some(t90));
    assert!(mcp.recall("archived").is_empty());
    let dry = mcp.call("forget_insight", json!({"query": "archived"}));
    assert_eq!(dry["matches"], json!([]));
    let result = mcp.call(
        "forget_insight",
        json!({"query": "archived", "confirm": true}),
    );
    assert_eq!(result["status"], "not_found");
    let brief = Command::new(bin())
        .current_dir(root)
        .args(["brief", "--stdout", "--task", "rollout"])
        .env("REPOLENS_CLOCK_OVERRIDE", t90)
        .output()
        .unwrap();
    assert!(brief.status.success(), "{brief:?}");
    assert!(!String::from_utf8(brief.stdout)
        .unwrap()
        .contains("archived rollout"));
    assert_eq!(fs::read(&graph).unwrap(), before);
    let deleted = mcp.call("forget_insight", json!({"id": old, "confirm": true}));
    assert_eq!(deleted["removedIds"], json!([old]));
}
