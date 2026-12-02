//! Field paths such as `metadata.name`, `items.0` or `metadata.annotations[slack.com/channel]`:
//! segments split on `.`, and a `[...]` segment holds one literal key, dots included. Shared by
//! lint, the engine's row selection and (mirrored) `field()` in `app/src/views/fields.ts`.

/// The keys of `path`, or why it is not a valid path.
pub fn segments(path: &str) -> Result<Vec<&str>, &'static str> {
    if path.is_empty() {
        return Err("empty");
    }
    if path.chars().any(char::is_whitespace) {
        return Err("contains whitespace");
    }
    let mut keys = Vec::new();
    let mut rest = path;
    loop {
        if rest.starts_with(']') {
            return Err("stray `]`");
        }
        if let Some(inner) = rest.strip_prefix('[') {
            let end = inner.find(']').ok_or("unclosed `[`")?;
            if end == 0 {
                return Err("empty `[]`");
            }
            keys.push(&inner[..end]);
            rest = &inner[end + 1..];
            match rest.chars().next() {
                None => return Ok(keys),
                Some('.') => rest = &rest[1..],
                Some('[') => {}
                Some(_) => return Err("text after `]`"),
            }
            continue;
        }
        let end = rest.find(['.', '[', ']']).unwrap_or(rest.len());
        if end == 0 {
            return Err("empty segment");
        }
        keys.push(&rest[..end]);
        rest = &rest[end..];
        match rest.chars().next() {
            None => return Ok(keys),
            Some('.') => rest = &rest[1..],
            _ => {} // `[` or `]`, handled at the top of the loop
        }
    }
}

#[cfg(test)]
mod tests {
    use super::segments;

    #[test]
    fn splits_dots_and_brackets() {
        assert_eq!(
            segments("metadata.annotations[slack.com/channel]"),
            Ok(vec!["metadata", "annotations", "slack.com/channel"])
        );
        assert_eq!(segments("a[b.c].d"), Ok(vec!["a", "b.c", "d"]));
        assert_eq!(segments("[x][y]"), Ok(vec!["x", "y"]));
        assert_eq!(segments("a.b"), Ok(vec!["a", "b"]));
    }

    #[test]
    fn names_the_problem() {
        for (path, problem) in [
            ("", "empty"),
            ("a b", "contains whitespace"),
            ("a..b", "empty segment"),
            (".a", "empty segment"),
            ("a.", "empty segment"),
            ("a[b", "unclosed `[`"),
            ("a[]", "empty `[]`"),
            ("a]b", "stray `]`"),
            ("a[b]c", "text after `]`"),
            ("a[b].", "empty segment"),
        ] {
            assert_eq!(segments(path), Err(problem), "{path}");
        }
    }
}
