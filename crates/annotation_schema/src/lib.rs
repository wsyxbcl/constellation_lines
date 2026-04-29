pub fn annotation_schema_version() -> &'static str {
    "0.0.0-bootstrap"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_annotation_schema_version() {
        assert_eq!(annotation_schema_version(), "0.0.0-bootstrap");
    }
}
