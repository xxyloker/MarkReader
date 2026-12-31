//! 导出：把 Markdown 渲染为可独立打开的 HTML 文档（内嵌主题 CSS）或 PDF。
//!
//! 解析使用独立的 `pulldown-cmark` 管线，与预览的 `TextView` 互不影响。

pub mod pdf;

pub use pdf::{export_pdf, suggested_pdf_name};

use crate::parse::gfm_options;
use pulldown_cmark::{Parser, html as cmark_html};
use std::path::Path;

/// 把 Markdown 渲染为正文 HTML 片段。
pub fn markdown_to_html(markdown: &str) -> String {
    let parser = Parser::new_ext(markdown, gfm_options());
    let mut body = String::with_capacity(markdown.len() * 3 / 2);
    cmark_html::push_html(&mut body, parser);
    body
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 导出文件名：把当前文件名（或标题）的扩展名替换为 `.html`。
pub fn suggested_html_name(title: &str) -> String {
    let title = title.trim();
    let stem = Path::new(if title.is_empty() { "未命名" } else { title })
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "未命名".to_string());
    format!("{stem}.html")
}

/// 把 Markdown 渲染为完整、可独立打开的 HTML 文档。
pub fn export_html(title: &str, markdown: &str, dark: bool) -> String {
    let body = markdown_to_html(markdown);
    let title = escape_html(if title.trim().is_empty() {
        "MarkReader"
    } else {
        title
    });
    let css = if dark { DARK_CSS } else { LIGHT_CSS };
    format!(
        "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{css}</style>\n</head>\n<body>\n<article class=\"markdown-body\">\n{body}</article>\n</body>\n</html>\n"
    )
}

const LIGHT_CSS: &str = r#":root{color-scheme:light}
html{font-size:16px}
body{margin:0;background:#ffffff;color:#24292f;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Noto Sans","Noto Sans CJK SC","PingFang SC","Microsoft YaHei",sans-serif;line-height:1.75;-webkit-font-smoothing:antialiased}
.markdown-body{max-width:860px;margin:0 auto;padding:48px 32px 80px}
h1,h2,h3,h4,h5,h6{margin:1.6em 0 .6em;font-weight:650;line-height:1.3}
h1{font-size:2em;padding-bottom:.3em;border-bottom:1px solid #e5e5e5}
h2{font-size:1.5em;padding-bottom:.3em;border-bottom:1px solid #e5e5e5}
h3{font-size:1.25em}h4{font-size:1.05em}h5{font-size:.95em}h6{font-size:.9em;color:#6b7280}
p,ul,ol,blockquote,table,pre{margin:0 0 1em}
a{color:#2563eb;text-decoration:none}a:hover{text-decoration:underline}
code{font-family:"JetBrains Mono","DejaVu Sans Mono",Consolas,"Liberation Mono",monospace;font-size:.9em;background:#f3f4f6;padding:.15em .35em;border-radius:4px}
pre{background:#f6f8fa;border:1px solid #e5e5e5;border-radius:8px;padding:14px 16px;overflow:auto}
pre code{background:transparent;padding:0;font-size:.88em;line-height:1.6}
blockquote{margin-left:0;padding:.2em 1em;border-left:4px solid #d0d7de;color:#57606a}
blockquote>:last-child{margin-bottom:0}
table{border-collapse:collapse;display:block;overflow:auto;max-width:100%}
th,td{border:1px solid #d0d7de;padding:6px 13px}
th{background:#f6f8fa;font-weight:600}
tr:nth-child(2n){background:#f9fafb}
img{max-width:100%;border-radius:4px}
hr{border:0;border-top:1px solid #e5e5e5;margin:2em 0}
ul,ol{padding-left:2em}
li+li{margin-top:.25em}
li:has(>input[type=checkbox]){list-style:none;margin-left:-1.4em}
input[type=checkbox]{margin-right:.45em}
.footnote-definition sup{margin-right:.3em}
@media print{body{background:#fff}.markdown-body{max-width:none;padding:0}}
"#;

const DARK_CSS: &str = r#":root{color-scheme:dark}
html{font-size:16px}
body{margin:0;background:#1e1f22;color:#d4d6da;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Noto Sans","Noto Sans CJK SC","PingFang SC","Microsoft YaHei",sans-serif;line-height:1.75;-webkit-font-smoothing:antialiased}
.markdown-body{max-width:860px;margin:0 auto;padding:48px 32px 80px}
h1,h2,h3,h4,h5,h6{margin:1.6em 0 .6em;font-weight:650;line-height:1.3;color:#e5e7eb}
h1{font-size:2em;padding-bottom:.3em;border-bottom:1px solid #2e3033}
h2{font-size:1.5em;padding-bottom:.3em;border-bottom:1px solid #2e3033}
h3{font-size:1.25em}h4{font-size:1.05em}h5{font-size:.95em}h6{font-size:.9em;color:#9097a3}
p,ul,ol,blockquote,table,pre{margin:0 0 1em}
a{color:#60a5fa;text-decoration:none}a:hover{text-decoration:underline}
code{font-family:"JetBrains Mono","DejaVu Sans Mono",Consolas,"Liberation Mono",monospace;font-size:.9em;background:#2a2c30;padding:.15em .35em;border-radius:4px}
pre{background:#18191c;border:1px solid #2e3033;border-radius:8px;padding:14px 16px;overflow:auto}
pre code{background:transparent;padding:0;font-size:.88em;line-height:1.6}
blockquote{margin-left:0;padding:.2em 1em;border-left:4px solid #3f434a;color:#9aa1ad}
blockquote>:last-child{margin-bottom:0}
table{border-collapse:collapse;display:block;overflow:auto;max-width:100%}
th,td{border:1px solid #3a3d42;padding:6px 13px}
th{background:#23252a;font-weight:600}
tr:nth-child(2n){background:#1b1c20}
img{max-width:100%;border-radius:4px}
hr{border:0;border-top:1px solid #2e3033;margin:2em 0}
ul,ol{padding-left:2em}
li+li{margin-top:.25em}
li:has(>input[type=checkbox]){list-style:none;margin-left:-1.4em}
input[type=checkbox]{margin-right:.45em}
.footnote-definition sup{margin-right:.3em}
@media print{body{background:#fff;color:#000}}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_html_renders_gfm_features_and_escapes_title() {
        let html = export_html(
            "A <B>",
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n\n~~del~~\n",
            false,
        );
        assert!(html.contains("<title>A &lt;B&gt;</title>"));
        assert!(html.contains("<table>"));
        assert!(html.contains("type=\"checkbox\""));
        assert!(html.contains("<del>del</del>"));
        assert!(html.contains("</html>"));
        assert!(html.contains("color-scheme:light"));
    }

    #[test]
    fn suggested_html_name_replaces_extension() {
        assert_eq!(suggested_html_name("笔记.md"), "笔记.html");
        assert_eq!(suggested_html_name("README.markdown"), "README.html");
        assert_eq!(suggested_html_name("无扩展名"), "无扩展名.html");
        assert_eq!(suggested_html_name("  "), "未命名.html");
    }
}
