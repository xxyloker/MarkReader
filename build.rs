//! 构建脚本：仅在 Windows 目标下把应用图标（`assets/icon.ico`）嵌入可执行文件，
//! 供 `gpui_platform_windows` 通过 `LoadImageW(hInstance, 1, ...)` 读取窗口图标。

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    embed_resource::compile(
        "assets/icon.rc",
        embed_resource::ParamsIncludeDirs(["assets"]),
    )
    .manifest_optional()
    .expect("嵌入 Windows 图标资源失败");
}
