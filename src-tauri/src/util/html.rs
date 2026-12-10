use crate::util::static_regex;

static_regex!(numeric_reference_regex, r"&#(x?[0-9a-fA-F]+);");

pub fn html_unescape(s: &str) -> String {
    let intermediate = s
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let mut result = String::with_capacity(intermediate.len());
    let mut last = 0;
    for cap in numeric_reference_regex().captures_iter(&intermediate) {
        let Some(m) = cap.get(0) else { continue };
        let Some(num_match) = cap.get(1) else {
            continue;
        };
        result.push_str(&intermediate[last..m.start()]);
        match decode_numeric_reference(num_match.as_str()) {
            Some(ch) => result.push(ch),
            None => result.push_str(m.as_str()),
        }
        last = m.end();
    }
    result.push_str(&intermediate[last..]);
    result
}

fn decode_numeric_reference(num_str: &str) -> Option<char> {
    let code_point = if let Some(hex) = num_str
        .strip_prefix('x')
        .or_else(|| num_str.strip_prefix('X'))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        num_str.parse::<u32>().ok()
    };
    code_point.and_then(char::from_u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescapes_named_and_numeric_references() {
        assert_eq!(
            html_unescape("&quot;a&quot; &amp; &lt;b&gt; &#39;c&apos;"),
            "\"a\" & <b> 'c'"
        );
        assert_eq!(html_unescape("&#12354;&#x3042;"), "ああ");
        assert_eq!(html_unescape("&amp;#65;"), "A");
    }

    #[test]
    fn keeps_invalid_numeric_references() {
        assert_eq!(html_unescape("&#xD800;"), "&#xD800;");
        assert_eq!(html_unescape("&#99999999999;"), "&#99999999999;");
        assert_eq!(html_unescape("plain"), "plain");
    }
}
