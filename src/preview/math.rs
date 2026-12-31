//! 数学公式插件：解析 `$...$`（行内）与 `$$...$$`（块级）公式，
//! 用轻量的 TeX → Unicode 美化转换做原生渲染（不依赖外部排版引擎）。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, IntoElement, Window, div};

/// 公式数据：原始 TeX 与是否块级。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathData {
    pub tex: String,
    pub display: bool,
}

pub struct MathInlinePlugin;
pub struct MathBlockPlugin;

impl MarkdownPlugin for MathInlinePlugin {
    fn name(&self) -> &str {
        "math-inline"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineMath(math) = node else {
            return None;
        };
        let tex = math.value.trim().to_string();
        let data = MathData {
            tex: tex.clone(),
            display: false,
        };
        Some(
            MarkdownNode::new("math-inline", data)
                .text(tex)
                .markdown(format!("${}$", math.value)),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = node.data::<MathData>().expect("math node data");
        let theme = cx.theme();
        div()
            .font_family(theme.font_family.clone())
            .text_color(theme.colors.foreground)
            .child(prettify_tex(&data.tex))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        Some(InlineElement::new(self.render(node, window, cx)))
    }
}

impl MarkdownPlugin for MathBlockPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "math-block"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Math(math) = node else {
            return None;
        };
        let tex = math.value.trim().to_string();
        let data = MathData {
            tex: tex.clone(),
            display: true,
        };
        Some(
            MarkdownNode::new("math-block", data)
                .text(tex)
                .markdown(cx.node_source(node).unwrap_or("").to_string()),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = node.data::<MathData>().expect("math node data");
        let theme = cx.theme();
        let colors = theme.colors;
        div().w_full().flex().justify_center().py_2().child(
            div()
                .px_4()
                .py_2()
                .rounded_md()
                .bg(colors.muted)
                .border_1()
                .border_color(colors.border)
                .font_family(theme.font_family.clone())
                .text_color(colors.foreground)
                .child(prettify_tex(&data.tex)),
        )
    }
}

// ---------------------------------------------------------------------------
// TeX → Unicode 美化
// ---------------------------------------------------------------------------

const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "ϑ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("omicron", "ο"),
    ("pi", "π"),
    ("varpi", "ϖ"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Upsilon", "Υ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("times", "×"),
    ("cdot", "·"),
    ("div", "÷"),
    ("pm", "±"),
    ("mp", "∓"),
    ("ast", "∗"),
    ("star", "⋆"),
    ("circ", "∘"),
    ("bullet", "•"),
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("equiv", "≡"),
    ("sim", "∼"),
    ("simeq", "≃"),
    ("propto", "∝"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("in", "∈"),
    ("notin", "∉"),
    ("ni", "∋"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("supset", "⊃"),
    ("supseteq", "⊇"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("emptyset", "∅"),
    ("varnothing", "∅"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("neg", "¬"),
    ("land", "∧"),
    ("lor", "∨"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("gets", "←"),
    ("leftrightarrow", "↔"),
    ("Rightarrow", "⇒"),
    ("Leftarrow", "⇐"),
    ("Leftrightarrow", "⇔"),
    ("mapsto", "↦"),
    ("implies", "⇒"),
    ("iff", "⇔"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("coprod", "∐"),
    ("int", "∫"),
    ("iint", "∬"),
    ("iiint", "∭"),
    ("oint", "∮"),
    ("sqrt", "√"),
    ("angle", "∠"),
    ("perp", "⊥"),
    ("parallel", "∥"),
    ("degree", "°"),
    ("prime", "′"),
    ("ldots", "…"),
    ("cdots", "⋯"),
    ("vdots", "⋮"),
    ("ddots", "⋱"),
    ("dots", "…"),
    ("quad", " "),
    ("qquad", "  "),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("cot", "cot"),
    ("sec", "sec"),
    ("csc", "csc"),
    ("arcsin", "arcsin"),
    ("arccos", "arccos"),
    ("arctan", "arctan"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("log", "log"),
    ("ln", "ln"),
    ("exp", "exp"),
    ("lim", "lim"),
    ("max", "max"),
    ("min", "min"),
    ("sup", "sup"),
    ("inf", "inf"),
    ("det", "det"),
    ("dim", "dim"),
    ("ker", "ker"),
    ("deg", "deg"),
    ("gcd", "gcd"),
    ("bmod", "mod"),
    ("mod", "mod"),
];

const TEXT_COMMANDS: &[&str] = &[
    "text",
    "textrm",
    "textbf",
    "textit",
    "mathrm",
    "mathbf",
    "mathit",
    "mathsf",
    "mathtt",
    "mathcal",
    "mathbb",
    "mathfrak",
    "operatorname",
    "boldsymbol",
    "bm",
    "mbox",
    "hbox",
];

const IGNORED_COMMANDS: &[&str] = &[
    "left",
    "right",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "bigr",
    "Bigl",
    "Bigr",
    "displaystyle",
    "textstyle",
    "limits",
    "nolimits",
    "begin",
    "end",
    "label",
    "tag",
    "nonumber",
    "notag",
];

fn superscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'k' => 'ᵏ',
        'm' => 'ᵐ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        _ => return None,
    })
}

fn subscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        _ => return None,
    })
}

/// 从 `chars[start]` 开始读取一个参数：`{...}` 分组或单个字符。
/// 返回（分组内容, 消费后的下一个下标）。
fn read_group(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut index = start;
    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }
    if index >= chars.len() {
        return None;
    }
    if chars[index] == '{' {
        let mut depth = 0usize;
        let mut out = String::new();
        let begin = index + 1;
        while index < chars.len() {
            match chars[index] {
                '{' => {
                    depth += 1;
                    if depth > 1 {
                        out.push('{');
                    }
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((chars[begin..index].iter().collect::<String>(), index + 1));
                    }
                    out.push('}');
                }
                ch => out.push(ch),
            }
            index += 1;
        }
        Some((out, chars.len()))
    } else if chars[index] == '\\' && index + 1 < chars.len() {
        // 参数是单个命令（如 \frac\alpha\beta）
        let mut end = index + 1;
        if chars[end].is_alphabetic() {
            while end < chars.len() && chars[end].is_alphabetic() {
                end += 1;
            }
        } else {
            end += 1;
        }
        Some((chars[index..end].iter().collect(), end))
    } else {
        Some((chars[index].to_string(), index + 1))
    }
}

#[allow(clippy::too_many_lines, clippy::cognitive_complexity)]
fn convert(chars: &[char]) -> String {
    let mut out = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\\' => {
                let Some(&next) = chars.get(index + 1) else {
                    index += 1;
                    continue;
                };
                if next.is_alphabetic() {
                    let mut end = index + 1;
                    while end < chars.len() && chars[end].is_alphabetic() {
                        end += 1;
                    }
                    let name: String = chars[index + 1..end].iter().collect();
                    index = end;

                    if name == "frac" || name == "dfrac" || name == "tfrac" {
                        let (num, after_num) = match read_group(chars, index) {
                            Some(pair) => pair,
                            None => {
                                out.push('/');
                                continue;
                            }
                        };
                        let (den, after_den) = match read_group(chars, after_num) {
                            Some(pair) => pair,
                            None => (String::new(), after_num),
                        };
                        index = after_den;
                        let num = convert(&num.chars().collect::<Vec<_>>());
                        let den = convert(&den.chars().collect::<Vec<_>>());
                        let wrap = |part: &str| -> String {
                            let chars: Vec<char> = part.chars().collect();
                            if chars.len() <= 1 || is_simple(&chars) {
                                part.to_string()
                            } else {
                                format!("({part})")
                            }
                        };
                        out.push_str(&wrap(&num));
                        out.push('/');
                        out.push_str(&wrap(&den));
                        continue;
                    }

                    if name == "sqrt" {
                        // 可选根指数 [n]
                        let mut rest = index;
                        let mut root_index = None;
                        while rest < chars.len() && chars[rest].is_whitespace() {
                            rest += 1;
                        }
                        if rest < chars.len()
                            && chars[rest] == '['
                            && let Some(close) = chars[rest..].iter().position(|&c| c == ']')
                        {
                            let inner: String = chars[rest + 1..rest + close].iter().collect();
                            root_index = Some(convert(&inner.chars().collect::<Vec<_>>()));
                            rest += close + 1;
                        }
                        let (body, after) = match read_group(chars, rest) {
                            Some(pair) => pair,
                            None => (String::new(), rest),
                        };
                        index = after;
                        if let Some(n) = root_index {
                            let mapped: Option<String> = n.chars().map(superscript).collect();
                            out.push_str(&mapped.unwrap_or(n));
                        }
                        out.push('√');
                        let converted = convert(&body.chars().collect::<Vec<_>>());
                        let body_chars: Vec<char> = converted.chars().collect();
                        if body_chars.len() <= 1 || is_simple(&body_chars) {
                            out.push_str(&converted);
                        } else {
                            out.push('(');
                            out.push_str(&converted);
                            out.push(')');
                        }
                        continue;
                    }

                    if TEXT_COMMANDS.contains(&name.as_str()) {
                        if let Some((body, after)) = read_group(chars, index) {
                            index = after;
                            if name == "text"
                                || name == "textrm"
                                || name == "mbox"
                                || name == "hbox"
                            {
                                out.push_str(&body);
                            } else {
                                out.push_str(&convert(&body.chars().collect::<Vec<_>>()));
                            }
                        }
                        continue;
                    }

                    if IGNORED_COMMANDS.contains(&name.as_str()) {
                        // \begin{...} / \end{...} 跳过其参数
                        let after_ws = chars[index..]
                            .iter()
                            .position(|c| !c.is_whitespace())
                            .map(|offset| index + offset)
                            .unwrap_or(chars.len());
                        if after_ws < chars.len()
                            && chars[after_ws] == '{'
                            && let Some((_, after)) = read_group(chars, after_ws)
                        {
                            index = after;
                        }
                        continue;
                    }

                    if let Some((_, symbol)) = SYMBOLS.iter().find(|(key, _)| *key == name) {
                        out.push_str(symbol);
                        continue;
                    }

                    // 未知命令：去掉反斜杠保留名字，至少还能读懂
                    out.push_str(&name);
                    continue;
                }

                // 单字符命令
                index += 2;
                match next {
                    ',' | ';' | ':' | '!' => {}
                    ' ' | '\t' => out.push(' '),
                    '\\' => out.push('\n'),
                    '{' | '}' | '_' | '%' | '#' | '&' | '$' => out.push(next),
                    '|' => out.push('‖'),
                    _ => out.push(next),
                }
            }
            '{' | '}' => {
                index += 1;
            }
            '^' | '_' => {
                let is_sup = ch == '^';
                let (group, after) = match read_group(chars, index + 1) {
                    Some(pair) => pair,
                    None => {
                        index += 1;
                        continue;
                    }
                };
                index = after;
                let trimmed = group.trim();
                let converted_chars: Vec<char> = convert(&trimmed.chars().collect::<Vec<_>>())
                    .chars()
                    .collect();
                let mapped: Option<String> = converted_chars
                    .iter()
                    .map(|c| {
                        if is_sup {
                            superscript(*c)
                        } else {
                            subscript(*c)
                        }
                    })
                    .collect();
                match mapped {
                    Some(mapped) => out.push_str(&mapped),
                    None => {
                        if is_sup {
                            out.push('^');
                        } else {
                            out.push('_');
                        }
                        if converted_chars.len() == 1 {
                            out.push(converted_chars[0]);
                        } else {
                            out.push('(');
                            out.extend(converted_chars);
                            out.push(')');
                        }
                    }
                }
            }
            '&' => {
                out.push(' ');
                index += 1;
            }
            '~' => {
                out.push(' ');
                index += 1;
            }
            other => {
                out.push(other);
                index += 1;
            }
        }
    }
    out
}

/// 若干简单字符（字母数字、一元符号、成对小括号）不需要再加括号。
fn is_simple(chars: &[char]) -> bool {
    chars.len() <= 1
        || chars.iter().all(|c| {
            c.is_alphanumeric()
                || matches!(c, '²' | '³' | '⁰' | '¹' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹')
        })
}

/// 把 TeX 公式转成便于阅读的 Unicode 近似文本。
pub fn prettify_tex(tex: &str) -> String {
    let chars: Vec<char> = tex.chars().collect();
    let text = convert(&chars);
    // 折叠多余空白（保留换行）
    let mut out = String::with_capacity(text.len());
    let mut last_space = false;
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = ch == '\n';
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greek_and_operators_convert() {
        assert_eq!(prettify_tex(r"\alpha + \beta \times \gamma"), "α + β × γ");
        assert_eq!(prettify_tex(r"x \le y \ge z \ne 0"), "x ≤ y ≥ z ≠ 0");
    }

    #[test]
    fn frac_and_sqrt_convert() {
        assert_eq!(prettify_tex(r"\frac{a}{b}"), "a/b");
        assert_eq!(prettify_tex(r"\frac{a+b}{c}"), "(a+b)/c");
        assert_eq!(prettify_tex(r"\sqrt{x^2 + y^2}"), "√(x² + y²)");
        assert_eq!(prettify_tex(r"\sqrt[3]{x}"), "³√x");
    }

    #[test]
    fn scripts_and_text_convert() {
        assert_eq!(prettify_tex(r"x^2 + y_1"), "x² + y₁");
        assert_eq!(prettify_tex(r"e^{i\pi}"), "e^(iπ)");
        assert_eq!(prettify_tex(r"\text{速度} = \frac{d}{t}"), "速度 = d/t");
    }

    #[test]
    fn unknown_commands_fall_back_to_name() {
        assert_eq!(prettify_tex(r"\unknown{x}"), "unknownx");
        assert_eq!(prettify_tex(r"\left( x \right)"), "( x )");
    }
}
