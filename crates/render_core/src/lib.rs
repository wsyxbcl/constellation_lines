pub fn renderer_backend() -> &'static str {
    "headless-bootstrap"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_renderer_backend_name() {
        assert_eq!(renderer_backend(), "headless-bootstrap");
    }
}
