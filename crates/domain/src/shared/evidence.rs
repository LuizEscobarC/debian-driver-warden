#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    title: String,
    lines: Vec<String>,
}

impl Evidence {
    pub fn new<L, S>(title: impl Into<String>, lines: L) -> Self
    where
        L: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            title: title.into(),
            lines: lines.into_iter().map(Into::into).collect(),
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}
