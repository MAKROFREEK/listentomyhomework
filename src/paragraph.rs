pub fn segment(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let line = line.trim();

        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
            continue;
        }

        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(line);
    }

    if !current.is_empty() {
        paragraphs.push(current);
    }

    paragraphs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> (String, Vec<String>) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/paragraphs");
        let input = fs::read_to_string(root.join(format!("{name}.txt"))).unwrap();
        let expected = fs::read_to_string(root.join(format!("{name}.expected"))).unwrap();

        (input, expected.lines().map(str::to_owned).collect())
    }

    #[test]
    fn golden_fixtures_pin_paragraph_boundaries_and_counts() {
        for name in [
            "empty",
            "short",
            "wrapped",
            "blank-lines",
            "markdown",
            "crlf",
        ] {
            let (input, expected) = fixture(name);

            assert_eq!(segment(&input), expected, "fixture {name}");
        }
    }

    #[test]
    fn segmentation_is_deterministic() {
        for name in [
            "empty",
            "short",
            "wrapped",
            "blank-lines",
            "markdown",
            "crlf",
        ] {
            let (input, _) = fixture(name);

            assert_eq!(segment(&input), segment(&input), "fixture {name}");
        }
    }
}
