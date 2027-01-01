//! Tantivy BM25 search index for wiki articles.
//!
//! Provides full-text search with English stemming, field boosts, and a custom
//! path tokenizer for code anchors. The index is stored at
//! `.repolens/wiki/.tantivy-v7/` inside the repo root.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use fs4::FileExt;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions, Value, STORED, STRING,
};
use tantivy::tokenizer::{
    Language, LowerCaser, RegexTokenizer, RemoveLongFilter, SimpleTokenizer, Stemmer, TextAnalyzer,
};
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, Term};
use tracing::{debug, info, warn};

use repolens_core::model::wiki::{WikiArticle, WikiIndex};
use repolens_core::path_safety::resolve_subpath_for_create;

use crate::store::WikiStore;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const EN_STEM_TOKENIZER: &str = "en_stem";
const PATH_TOKENIZER: &str = "path_tok";
const RAW_LOWER_TOKENIZER: &str = "raw_lower";
const WRITER_HEAP_SIZE_BULK: usize = 50_000_000;
const WRITER_HEAP_SIZE_SINGLE: usize = 15_000_000;

// ---------------------------------------------------------------------------
// Result type
// ---------------------------------------------------------------------------

/// A single search result from the tantivy index.
#[derive(Debug, Clone)]
pub struct IndexSearchResult {
    pub article_id: String,
    pub bm25_score: f32,
}

// ---------------------------------------------------------------------------
// Schema helpers
// ---------------------------------------------------------------------------

/// Field handles returned by [`build_schema`].
struct WikiFields {
    id: Field,
    title: Field,
    summary: Field,
    body: Field,
    tags: Field,
    anchors: Field,
    article_type: Field,
}

fn text_options_stemmed_stored() -> TextOptions {
    TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(EN_STEM_TOKENIZER)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        )
        .set_stored()
}

fn text_options_stemmed_not_stored() -> TextOptions {
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(EN_STEM_TOKENIZER)
            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
    )
}

fn text_options_raw_stored() -> TextOptions {
    TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(RAW_LOWER_TOKENIZER)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        )
        .set_stored()
}

fn text_options_path_stored() -> TextOptions {
    TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(PATH_TOKENIZER)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        )
        .set_stored()
}

fn build_schema() -> (Schema, WikiFields) {
    let mut builder = Schema::builder();

    let id = builder.add_text_field("id", STRING | STORED);
    let title = builder.add_text_field("title", text_options_stemmed_stored());
    let summary = builder.add_text_field("summary", text_options_stemmed_stored());
    let body = builder.add_text_field("body", text_options_stemmed_not_stored());
    let tags = builder.add_text_field("tags", text_options_raw_stored());
    let anchors = builder.add_text_field("anchors", text_options_path_stored());
    let article_type = builder.add_text_field("article_type", STRING | STORED);

    let schema = builder.build();
    let fields = WikiFields {
        id,
        title,
        summary,
        body,
        tags,
        anchors,
        article_type,
    };
    (schema, fields)
}

// ---------------------------------------------------------------------------
// Tokenizer registration
// ---------------------------------------------------------------------------

fn register_tokenizers(index: &Index) {
    // English stemmer tokenizer
    let en_stem = TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(Stemmer::new(Language::English))
        .build();
    index.tokenizers().register(EN_STEM_TOKENIZER, en_stem);

    // Raw-lowercase tokenizer for tags: splits on whitespace, lowercases,
    // but no stemming — tag "auth" must not match "authentication".
    let raw_lower = TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .build();
    index.tokenizers().register(RAW_LOWER_TOKENIZER, raw_lower);

    // Path tokenizer: splits on `/`, `::`, `\`, and `.` — keeps path segments
    // as individual tokens (e.g. "src/auth/middleware.rs" -> ["src", "auth", "middleware", "rs"]).
    let path_tok =
        TextAnalyzer::builder(RegexTokenizer::new(r"[a-zA-Z0-9_]+").expect("valid regex"))
            .filter(LowerCaser)
            .build();
    index.tokenizers().register(PATH_TOKENIZER, path_tok);
}

// ---------------------------------------------------------------------------
// Index directory
// ---------------------------------------------------------------------------

fn tantivy_dir(repo_root: &Path) -> Result<PathBuf> {
    Ok(resolve_subpath_for_create(
        repo_root,
        ".repolens/wiki/.tantivy-v7",
    )?)
}

// ---------------------------------------------------------------------------
// WikiSearchIndex
// ---------------------------------------------------------------------------

/// Manages a tantivy BM25 search index over wiki articles.
pub struct WikiSearchIndex {
    index: Index,
    reader: IndexReader,
    fields: WikiFields,
}

impl WikiSearchIndex {
    /// Use a separate cache because older RepoLens releases cannot read format 7.
    pub fn open(repo_root: &Path) -> Result<Self> {
        Ok(Self::open_or_build(repo_root)?.0)
    }

    /// Reindex each article once, including when the cache is missing or unreadable.
    pub fn rebuild_on_disk(repo_root: &Path) -> Result<usize> {
        let (index, rebuilt_count) = Self::open_or_build(repo_root)?;
        if let Some(count) = rebuilt_count {
            return Ok(count);
        }
        let wiki = WikiStore::load_index_for_rebuild(repo_root)?;
        index.rebuild(&wiki, repo_root)?;
        Ok(wiki.articles.len())
    }

    /// Return the article count only when this call built the cache.
    fn open_or_build(repo_root: &Path) -> Result<(Self, Option<usize>)> {
        let dir = tantivy_dir(repo_root)?;
        if dir.is_dir() && !dir.is_symlink() {
            if let Ok(index) = Self::open_existing(&dir) {
                return Ok((index, None));
            }
        }

        // Serialize creation and repair only. Another opener may have published a
        // valid cache while we waited, so check it again under the sibling lock.
        let parent = dir.parent().context("Missing wiki search cache parent")?;
        fs::create_dir_all(parent)?;
        let lock_path = parent.join(".tantivy-v7.lock");
        ensure!(
            !lock_path.is_symlink(),
            "Unexpected wiki cache lock symlink"
        );
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.lock_exclusive()
            .context("Failed to lock wiki cache creation")?;

        let exists = dir.try_exists()?;
        if exists {
            ensure!(
                dir.is_dir() && !dir.is_symlink(),
                "Expected a wiki search cache directory"
            );
            match Self::open_existing(&dir) {
                Ok(index) => return Ok((index, None)),
                Err(e) => warn!(error = %e, "Rebuilding unreadable wiki search cache"),
            }
        }

        // Publish only a complete index. A failed rebuild must be retried on next open.
        let wiki = WikiStore::load_index_for_rebuild(repo_root)?;
        let staging = tempfile::Builder::new()
            .prefix(".tantivy-build-")
            .tempdir_in(parent)?;
        {
            let (schema, fields) = build_schema();
            let index = Index::create_in_dir(staging.path(), schema)?;
            let cache = Self::from_index(index, fields)?;
            if !wiki.articles.is_empty() {
                cache.rebuild(&wiki, repo_root)?;
            }
        }

        if exists {
            // Keep the old directory intact in case it contains unrelated files.
            let backup = parent.join(format!(".tantivy-unreadable-{}", uuid::Uuid::new_v4()));
            fs::rename(&dir, &backup)?;
            warn!(path = %backup.display(), "Saved unreadable wiki search cache");
        }
        fs::rename(staging.path(), &dir).context("Failed to publish wiki search cache")?;
        // The former staging path is free for reuse and no longer ours to clean up.
        let _ = staging.keep();
        Ok((Self::open_existing(&dir)?, Some(wiki.articles.len())))
    }

    fn open_existing(dir: &Path) -> Result<Self> {
        let (schema, fields) = build_schema();
        let index = Index::open_in_dir(dir)?;
        ensure!(index.schema() == schema, "Unexpected wiki search schema");
        Self::from_index(index, fields)
    }

    /// Create an in-RAM index for testing.
    pub fn open_in_ram() -> Result<Self> {
        let (schema, fields) = build_schema();
        Self::from_index(Index::create_in_ram(schema), fields)
    }

    fn from_index(index: Index, fields: WikiFields) -> Result<Self> {
        register_tokenizers(&index);
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .context("Failed to create tantivy reader")?;

        Ok(Self {
            index,
            reader,
            fields,
        })
    }

    /// Rebuild the entire index from a [`WikiIndex`] by reading article bodies
    /// from disk via [`WikiStore::read_article`].
    pub fn rebuild(&self, wiki_index: &WikiIndex, repo_root: &Path) -> Result<()> {
        let mut writer: IndexWriter<TantivyDocument> = self
            .index
            .writer(WRITER_HEAP_SIZE_BULK)
            .context("Failed to create tantivy writer")?;

        // Delete and replace in one commit so a read failure preserves the prior search results.
        writer.delete_all_documents()?;
        for article in &wiki_index.articles {
            let body = WikiStore::read_article(repo_root, article)
                .with_context(|| format!("Failed to index wiki article {}", article.id))?;
            add_article_doc(&mut writer, &self.fields, article, &body)?;
        }

        writer.commit().context("Failed to commit rebuild")?;
        self.reader.reload()?;
        info!(
            articles = wiki_index.articles.len(),
            "Rebuilt tantivy index"
        );
        Ok(())
    }

    /// Insert or update a single article in the index.
    ///
    /// Deletes any existing document with the same ID first, then adds the new
    /// one.
    pub fn upsert(&self, article: &WikiArticle, body: &str) -> Result<()> {
        let mut writer: IndexWriter<TantivyDocument> =
            self.index
                .writer(WRITER_HEAP_SIZE_SINGLE)
                .context("Failed to create tantivy writer")?;

        let id_term = Term::from_field_text(self.fields.id, &article.id);
        writer.delete_term(id_term);

        add_article_doc(&mut writer, &self.fields, article, body)?;

        writer.commit().context("Failed to commit upsert")?;
        self.reader.reload()?;
        debug!(article_id = %article.id, "Upserted article in tantivy index");
        Ok(())
    }

    /// Remove an article from the index by ID.
    pub fn remove(&self, article_id: &str) -> Result<()> {
        let mut writer: IndexWriter<TantivyDocument> =
            self.index
                .writer(WRITER_HEAP_SIZE_SINGLE)
                .context("Failed to create tantivy writer")?;

        let id_term = Term::from_field_text(self.fields.id, article_id);
        writer.delete_term(id_term);

        writer.commit().context("Failed to commit remove")?;
        self.reader.reload()?;
        debug!(article_id, "Removed article from tantivy index");
        Ok(())
    }

    /// Search the index using BM25 scoring.
    ///
    /// When `phrase` is true, the query string is wrapped in double quotes to
    /// perform a phrase query. Results are returned sorted by BM25 score
    /// descending.
    pub fn search(
        &self,
        query_str: &str,
        phrase: bool,
        limit: usize,
    ) -> Result<Vec<IndexSearchResult>> {
        let searcher = self.reader.searcher();

        let mut parser = QueryParser::for_index(
            &self.index,
            vec![
                self.fields.title,
                self.fields.summary,
                self.fields.body,
                self.fields.tags,
                self.fields.anchors,
            ],
        );

        // Set field boosts
        parser.set_field_boost(self.fields.title, 3.0);
        parser.set_field_boost(self.fields.summary, 2.0);
        parser.set_field_boost(self.fields.body, 1.0);
        parser.set_field_boost(self.fields.tags, 2.0);
        parser.set_field_boost(self.fields.anchors, 1.5);

        let effective_query = if phrase {
            format!("\"{}\"", query_str)
        } else {
            query_str.to_string()
        };

        let query = parser
            .parse_query(&effective_query)
            .with_context(|| format!("Failed to parse query: {}", effective_query))?;

        let top_docs = searcher
            .search(&query, &TopDocs::with_limit(limit).order_by_score())
            .context("Tantivy search failed")?;

        let mut results = Vec::with_capacity(top_docs.len());
        for (score, doc_address) in top_docs {
            let doc: TantivyDocument = searcher
                .doc(doc_address)
                .context("Failed to retrieve document")?;

            if let Some(id_value) = doc.get_first(self.fields.id) {
                if let Some(id_str) = id_value.as_str() {
                    results.push(IndexSearchResult {
                        article_id: id_str.to_string(),
                        bm25_score: score,
                    });
                }
            }
        }

        Ok(results)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn add_article_doc(
    writer: &mut IndexWriter<TantivyDocument>,
    fields: &WikiFields,
    article: &WikiArticle,
    body: &str,
) -> Result<()> {
    let article_type_str = article.article_type.as_str();

    let mut doc = TantivyDocument::default();
    doc.add_text(fields.id, &article.id);
    doc.add_text(fields.title, &article.title);
    doc.add_text(fields.summary, &article.summary);
    doc.add_text(fields.body, body);
    doc.add_text(fields.tags, article.tags.join(" "));
    doc.add_text(fields.anchors, article.anchors.join(" "));
    doc.add_text(fields.article_type, article_type_str);

    writer.add_document(doc)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use repolens_core::model::wiki::{ArticleType, Staleness, WikiIndex};
    use tempfile::tempdir;
    use time::OffsetDateTime;

    fn make_article(
        id: &str,
        title: &str,
        summary: &str,
        tags: Vec<&str>,
        anchors: Vec<&str>,
        article_type: ArticleType,
    ) -> WikiArticle {
        let now = OffsetDateTime::now_utc();
        WikiArticle {
            id: id.to_string(),
            title: title.to_string(),
            article_type,
            path: format!("articles/concept/{}.md", id),
            anchors: anchors.into_iter().map(String::from).collect(),
            memory_refs: vec![],
            tags: tags.into_iter().map(String::from).collect(),
            confidence: 0.9,
            staleness: Staleness::Fresh,
            summary: summary.to_string(),
            created_at: now,
            updated_at: now,
            source: None,
        }
    }

    #[test]
    fn build_and_query_basic() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let article = make_article(
            "art-1",
            "Authentication Overview",
            "How the auth system works",
            vec!["auth"],
            vec![],
            ArticleType::Overview,
        );
        idx.upsert(
            &article,
            "Detailed body about authentication flows and tokens.",
        )
        .unwrap();

        let results = idx.search("authentication", false, 10).unwrap();
        assert!(!results.is_empty(), "should find the article");
        assert_eq!(results[0].article_id, "art-1");
        assert!(results[0].bm25_score > 0.0);
    }

    #[test]
    fn stemming_matches() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let article = make_article(
            "cfg-1",
            "Configuration Guide",
            "How to configure the system",
            vec![],
            vec![],
            ArticleType::Concept,
        );
        idx.upsert(&article, "This guide covers configuring all modules.")
            .unwrap();

        // "configuring" should match "configuration" and "configure" via stemming
        let results = idx.search("configuring", false, 10).unwrap();
        assert!(
            !results.is_empty(),
            "stemming should match 'configuring' to 'configuration'"
        );
        assert_eq!(results[0].article_id, "cfg-1");
    }

    #[test]
    fn title_boosted_over_body() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        // Article A: "authentication" in title
        let art_a = make_article(
            "title-match",
            "Authentication Module",
            "Overview of the module",
            vec![],
            vec![],
            ArticleType::Entity,
        );
        idx.upsert(&art_a, "This module handles logins.").unwrap();

        // Article B: "authentication" only in body
        let art_b = make_article(
            "body-match",
            "Security Module",
            "Overview of security",
            vec![],
            vec![],
            ArticleType::Entity,
        );
        idx.upsert(
            &art_b,
            "This module performs authentication checks on every request.",
        )
        .unwrap();

        let results = idx.search("authentication", false, 10).unwrap();
        assert!(results.len() >= 2, "both articles should match");
        assert_eq!(
            results[0].article_id, "title-match",
            "title match should rank above body-only match"
        );
    }

    #[test]
    fn phrase_query() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let art_di = make_article(
            "di-article",
            "Dependency Injection Pattern",
            "How DI works in the codebase",
            vec![],
            vec![],
            ArticleType::Concept,
        );
        idx.upsert(
            &art_di,
            "The dependency injection pattern decouples components.",
        )
        .unwrap();

        let art_other = make_article(
            "dep-article",
            "Dependency Management",
            "Managing project dependencies and injection of configs",
            vec![],
            vec![],
            ArticleType::Concept,
        );
        idx.upsert(
            &art_other,
            "This covers dependency resolution. Injection is also discussed.",
        )
        .unwrap();

        let results = idx.search("dependency injection", true, 10).unwrap();
        assert!(!results.is_empty(), "phrase query should find matches");
        assert_eq!(
            results[0].article_id, "di-article",
            "exact phrase match should rank first"
        );
    }

    #[test]
    fn upsert_replaces_existing() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let article = make_article(
            "art-1",
            "Old Title About Caching",
            "Old summary about caching",
            vec!["caching"],
            vec![],
            ArticleType::Concept,
        );
        idx.upsert(&article, "Old body about caching strategies.")
            .unwrap();

        // Verify old content is found
        let results = idx.search("caching", false, 10).unwrap();
        assert!(!results.is_empty(), "old content should be searchable");

        // Upsert with completely new content
        let updated = make_article(
            "art-1",
            "New Title About Routing",
            "New summary about routing",
            vec!["routing"],
            vec![],
            ArticleType::Concept,
        );
        idx.upsert(&updated, "New body about routing strategies.")
            .unwrap();

        // Old content should be gone
        let old_results = idx.search("caching", false, 10).unwrap();
        assert!(
            old_results.is_empty(),
            "old content should not be found after upsert"
        );

        // New content should be found
        let new_results = idx.search("routing", false, 10).unwrap();
        assert!(!new_results.is_empty(), "new content should be searchable");
        assert_eq!(new_results[0].article_id, "art-1");
    }

    #[test]
    fn remove_deletes_from_index() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let article = make_article(
            "art-1",
            "Logging Framework",
            "How logging works",
            vec![],
            vec![],
            ArticleType::Entity,
        );
        idx.upsert(&article, "Detailed info about the logging framework.")
            .unwrap();

        // Verify it exists
        let results = idx.search("logging", false, 10).unwrap();
        assert!(!results.is_empty(), "article should be found before remove");

        // Remove it
        idx.remove("art-1").unwrap();

        // Verify it is gone
        let results = idx.search("logging", false, 10).unwrap();
        assert!(
            results.is_empty(),
            "article should not be found after remove"
        );
    }

    #[test]
    fn anchor_path_searchable() {
        let idx = WikiSearchIndex::open_in_ram().unwrap();

        let article = make_article(
            "mw-article",
            "Auth Middleware",
            "Authentication middleware layer",
            vec![],
            vec!["src/auth/middleware.rs", "src/auth/mod.rs"],
            ArticleType::Entity,
        );
        idx.upsert(&article, "The middleware intercepts requests.")
            .unwrap();

        // Search for a path segment
        let results = idx.search("middleware", false, 10).unwrap();
        assert!(
            !results.is_empty(),
            "'middleware' should match anchor 'src/auth/middleware.rs'"
        );
        assert_eq!(results[0].article_id, "mw-article");
    }

    fn write_wiki(root: &Path) -> WikiIndex {
        let article = make_article(
            "existing-article",
            "Authentication Overview",
            "How authentication works",
            vec!["auth"],
            vec![],
            ArticleType::Overview,
        );

        let wiki_index = WikiIndex {
            schema_version: "1.0".to_string(),
            updated_at: OffsetDateTime::now_utc(),
            articles: vec![article.clone()],
        };
        WikiStore::save_index(root, &wiki_index).unwrap();
        WikiStore::write_article(
            root,
            &article,
            "Detailed body about authentication flows and tokens.",
        )
        .unwrap();

        wiki_index
    }

    #[test]
    fn first_open_indexes_existing_bodies_and_preserves_the_legacy_cache() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let article = &write_wiki(root).articles[0];
        let wiki = root.join(".repolens/wiki");
        let markdown = fs::read(wiki.join(&article.path)).unwrap();
        let metadata = fs::read(wiki.join("wiki-index.json")).unwrap();
        let legacy = wiki.join(".tantivy");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("meta.json"), "older cache").unwrap();

        let idx = WikiSearchIndex::open(root).unwrap();
        assert!(wiki.join(".tantivy-v7/meta.json").is_file());
        let results = idx.search("flows and tokens", true, 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].article_id, article.id);
        idx.upsert(article, "replacement").unwrap();
        drop(idx);
        let idx = WikiSearchIndex::open(root).unwrap();
        assert_eq!(idx.search("replacement", false, 10).unwrap().len(), 1);
        idx.remove(&article.id).unwrap();

        assert_eq!(fs::read(legacy.join("meta.json")).unwrap(), b"older cache");
        assert_eq!(fs::read(wiki.join(&article.path)).unwrap(), markdown);
        assert_eq!(fs::read(wiki.join("wiki-index.json")).unwrap(), metadata);
    }

    #[cfg(unix)]
    #[test]
    fn cache_must_not_follow_a_link_to_the_legacy_index() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_wiki(root);
        let legacy = root.join(".repolens/wiki/.tantivy");
        fs::create_dir(&legacy).unwrap();
        let cache = tantivy_dir(root).unwrap();
        std::os::unix::fs::symlink(&legacy, &cache).unwrap();
        assert!(WikiSearchIndex::open(root).is_err());
        assert!(cache.is_symlink());
        assert_eq!(fs::read_dir(legacy).unwrap().count(), 0);
    }

    #[test]
    fn unreadable_cache_is_preserved_and_rebuilt_from_wiki() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_wiki(root);
        let cache = tantivy_dir(root).unwrap();
        fs::create_dir(&cache).unwrap();
        fs::write(cache.join("meta.json"), "invalid").unwrap();
        fs::write(cache.join("keep.txt"), "unrelated").unwrap();
        let idx = WikiSearchIndex::open(root).unwrap();
        assert_eq!(idx.search("tokens", false, 10).unwrap().len(), 1);
        assert!(fs::read_dir(cache.parent().unwrap()).unwrap().any(|entry| {
            fs::read(entry.unwrap().path().join("keep.txt"))
                .ok()
                .as_deref()
                == Some(b"unrelated")
        }));
    }

    #[test]
    fn explicit_rebuild_commits_once_on_first_use_and_refreshes_existing_cache() {
        let control = tempdir().unwrap();
        write_wiki(control.path());
        let one_build = WikiSearchIndex::open(control.path()).unwrap();
        let dir = tempdir().unwrap();
        let root = dir.path();
        let wiki = write_wiki(root);
        assert_eq!(WikiSearchIndex::rebuild_on_disk(root).unwrap(), 1);
        let index = WikiSearchIndex::open(root).unwrap();
        // A second delete/add commit would advance the operation stamp.
        assert_eq!(
            index.index.load_metas().unwrap().opstamp,
            one_build.index.load_metas().unwrap().opstamp
        );

        WikiStore::write_article(root, &wiki.articles[0], "replacement").unwrap();
        assert_eq!(WikiSearchIndex::rebuild_on_disk(root).unwrap(), 1);
        let refreshed = WikiSearchIndex::open(root).unwrap();
        assert_eq!(refreshed.search("replacement", false, 10).unwrap().len(), 1);
        assert!(refreshed.search("tokens", false, 10).unwrap().is_empty());
    }

    #[test]
    fn concurrent_openers_share_one_new_or_repaired_cache() {
        for repair in [false, true] {
            let dir = tempdir().unwrap();
            let root = dir.path();
            write_wiki(root);
            let cache = tantivy_dir(root).unwrap();
            if repair {
                fs::create_dir(&cache).unwrap();
                fs::write(cache.join("meta.json"), "broken").unwrap();
            }
            let start = std::sync::Barrier::new(4);
            std::thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| {
                        start.wait();
                        let index = WikiSearchIndex::open(root).unwrap();
                        assert_eq!(index.search("tokens", false, 10).unwrap().len(), 1);
                    });
                }
            });
            let backups = fs::read_dir(cache.parent().unwrap())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .filter(|name| name.to_string_lossy().starts_with(".tantivy-unreadable-"))
                .count();
            assert_eq!(backups, usize::from(repair));
        }
    }

    #[test]
    fn failed_rebuild_does_not_publish_an_empty_cache() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let wiki = root.join(".repolens/wiki");
        fs::create_dir_all(&wiki).unwrap();
        fs::write(wiki.join("wiki-index.json"), "invalid").unwrap();
        assert!(WikiSearchIndex::open(root).is_err());
        assert!(!tantivy_dir(root).unwrap().exists());

        let index = write_wiki(root);
        let article = wiki.join(&index.articles[0].path);
        fs::remove_file(&article).unwrap();
        assert!(WikiSearchIndex::open(root).is_err());
        assert!(!tantivy_dir(root).unwrap().exists());

        write_wiki(root);
        let idx = WikiSearchIndex::open(root).unwrap();
        fs::remove_file(&article).unwrap();
        assert!(idx.rebuild(&index, root).is_err());
        drop(idx);
        let reopened = WikiSearchIndex::open(root).unwrap();
        assert_eq!(reopened.search("tokens", false, 10).unwrap().len(), 1);
    }
}
