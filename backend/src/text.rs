//! Small helpers for text people read.

/// "1 service" or "3 services".
pub fn plural(count: i64, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_is_singular() {
        assert_eq!(plural(0, "check"), "0 checks");
        assert_eq!(plural(1, "check"), "1 check");
        assert_eq!(plural(2, "check"), "2 checks");
    }
}
