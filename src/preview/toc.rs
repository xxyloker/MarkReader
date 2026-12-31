//! 目录（TOC）插件：遇到单独一行的 `[TOC]` / `[toc]` 时渲染文档标题列表，
//! 点击条目可跳转到编辑区对应行。

use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::prelude::*;
use gpui_kit::{App, IntoElement, SharedString, Window, div, px};

use crate::parse::Heading;

/// 点击目录条目时回调的跳转函数（参数为标题所在的 0 起始行号）。
pub type JumpFn = Arc<dyn Fn(usize, &mut Window, &mut App) + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TocData {
    pub headings: Vec<Heading>,
}

pub struct TocPlugin {
    headings: Vec<Heading>,
    on_jump: Option<JumpFn>,
}

impl TocPlugin {
    pub fn new(headings: Vec<Heading>, on_jump: Option<JumpFn>) -> Self {
        Self { headings, on_jump }
    }
}

impl MarkdownPlugin for TocPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "toc"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        if !matches!(node, markdown_ast::Node::Paragraph(_)) {
            return None;
        }
        let source = cx.node_source(node)?.trim();
        if !source.eq_ignore_ascii_case("[toc]") {
            return None;
        }
        Some(
            MarkdownNode::new(
                "toc",
                TocData {
                    headings: self.headings.clone(),
                },
            )
            .text("目录")
            .markdown(source.to_string()),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = node.data::<TocData>().expect("toc node data");
        let theme = cx.theme();
        let fg = theme.colors.foreground;
        let muted = theme.colors.muted_foreground;
        let accent = theme.colors.accent;
        let border = theme.colors.border;
        let font = theme.font_family.clone();

        let mut container = div()
            .flex()
            .flex_col()
            .gap_1()
            .my_1()
            .pl_3()
            .border_l_2()
            .border_color(border)
            .font_family(font);

        if data.headings.is_empty() {
            return container.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child("（文档中没有标题）"),
            );
        }

        for (index, heading) in data.headings.iter().enumerate() {
            let indent = heading.level.saturating_sub(1) as f32 * 14.0;
            let line = heading.line;
            let on_jump = self.on_jump.clone();
            let item = div()
                .id(SharedString::from(format!("toc-{index}-{line}")))
                .ml(px(indent))
                .text_sm()
                .text_color(if heading.level <= 1 { fg } else { muted })
                .cursor_pointer()
                .hover(|style| style.text_color(accent))
                .child(SharedString::from(heading.title.clone()));
            let item = match on_jump {
                Some(callback) => item.on_click(move |_event, window, cx| {
                    callback(line, window, cx);
                }),
                None => item,
            };
            container = container.child(item.into_any_element());
        }
        container
    }
}
