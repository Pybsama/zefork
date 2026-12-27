use std::{
  collections::HashSet,
  path::{Path, PathBuf},
};

use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};

/// Creates a `GlobSet` from a collection of glob patterns.
fn create_glob_set(patterns: &[String]) -> Result<GlobSet> {
  let mut builder = GlobSetBuilder::new();

  for pattern in patterns {
    builder.add(Glob::new(pattern)?);
  }

  Ok(builder.build()?)
}

/// Checks if a path matches any of the provided glob patterns.
///
/// Returns `true` if the path matches any of the patterns, otherwise
/// returns `false`.
pub fn is_match(path: &Path, patterns: &[String]) -> Result<bool> {
  if patterns.is_empty() {
    return Ok(false);
  }

  let glob_set = create_glob_set(patterns)?;
  Ok(glob_set.is_match(path))
}

/// Collects all file paths in a directory that match the given glob
/// patterns.
///
/// Returns a `HashSet` of matching file paths.
pub fn matched_paths(
  base_dir: &Path,
  patterns: &[String],
) -> Result<HashSet<PathBuf>> {
  let mut matched_files = HashSet::new();

  if patterns.is_empty() {
    return Ok(matched_files);
  }

  let glob_set = create_glob_set(patterns)?;

  crate::common::visit_deep(base_dir, &mut |entry| {
    let path = entry.path();

    if let Ok(relative_path) = path.strip_prefix(base_dir) {
      if path.is_file() && glob_set.is_match(relative_path) {
        matched_files.insert(path.to_path_buf());
      }
    }
  })?;

  Ok(matched_files)
}

#[cfg(test)]
mod tests {
  use std::{fs, path::Path};

  use super::{is_match, matched_paths};

  #[test]
  fn is_match_handles_empty_valid_and_invalid_patterns() {
    assert!(!is_match(Path::new("a.html"), &[]).unwrap());
    assert!(is_match(
      Path::new("sub/widget.html"),
      &["**/*.html".to_string()],
    )
    .unwrap());
    assert!(
      !is_match(Path::new("style.css"), &["*.html".to_string()]).unwrap()
    );
    assert!(
      is_match(Path::new("a.html"), &["[unclosed".to_string()]).is_err()
    );
  }

  #[test]
  fn matched_paths_collects_nested_matching_files_only() {
    let dir = std::env::temp_dir()
      .join(format!("zefork-glob-test-{}", uuid::Uuid::new_v4()));
    let nested = dir.join("sub");
    fs::create_dir_all(&nested).unwrap();
    let html_file = dir.join("index.html");
    let nested_css = nested.join("styles.css");
    let ignored_txt = nested.join("notes.txt");
    fs::write(&html_file, "").unwrap();
    fs::write(&nested_css, "").unwrap();
    fs::write(&ignored_txt, "").unwrap();

    let matches =
      matched_paths(&dir, &["*.html".to_string(), "**/*.css".to_string()]);
    let _ = fs::remove_dir_all(&dir);
    let matches = matches.unwrap();

    assert!(matches.contains(&html_file));
    assert!(matches.contains(&nested_css));
    assert!(!matches.contains(&ignored_txt));
    assert!(!matches.contains(&nested));
  }
}
