#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NodePath {
    pub is_absolute: bool,
    pub segments: Vec<String>,
}

impl NodePath {
    pub fn from_str(path: &str) -> Self {
        let is_absolute = path.starts_with('/');
        let segments = path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();

        Self {
            is_absolute,
            segments,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

impl<T: AsRef<str>> From<T> for NodePath {
    fn from(s: T) -> Self {
        NodePath::from_str(s.as_ref())
    }
}
