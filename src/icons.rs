use gpui::{prelude::*, *};
use std::borrow::Cow;

pub fn icon(name: &'static str, size: f32) -> Svg {
    svg()
        .path(name)
        .text_color(rgb(match name {
            "play" | "pause" => 0x030303,
            "speaker" | "mute" | "expand" | "waves" | "shrink" | "right" | "max" | "minus"
            | "close" | "shuffle" | "repeat" => 0xb4b4b4,
            _ => 0xf6f6f6,
        }))
        .size(px(size))
        .flex_none()
}
pub struct Icons;
impl AssetSource for Icons {
    fn load(&self, name: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let path = match name {
            "mark" => "M0 15 4 7h3L3 15zM4 19 13 1h3L7 19zM8 23 17 5h3l-9 18zM17 17l4-8h3l-4 8z",
            "play" => "M6 4.4Q6 2 8.2 3.3L21 10.8Q23 12 21 13.2L8.2 20.7Q6 22 6 19.6Z",
            "pause" => {
                "M5 4Q5 3 6 3H9Q10 3 10 4V20Q10 21 9 21H6Q5 21 5 20ZM14 4Q14 3 15 3H18Q19 3 19 4V20Q19 21 18 21H15Q14 21 14 20Z"
            }
            "prev" => "M3 4H6V11L18.6 3.9Q20 3.2 20 5V19Q20 20.8 18.6 20.1L6 13V20H3Z",
            "next" => "M21 4H18V11L5.4 3.9Q4 3.2 4 5V19Q4 20.8 5.4 20.1L18 13V20H21Z",
            "shuffle" => {
                "M2 6H5C11 6 13 18 18 18H22M18 14L22 18L18 22M2 18H5Q7 18 9 15M14 9Q16 6 18 6H22M18 2L22 6L18 10"
            }
            "repeat" => "M3 12V10Q3 6 7 6H21L17 2M21 6L17 10M21 12V14Q21 18 17 18H3L7 22M3 18L7 14",
            "one" => {
                "M3 12V10Q3 6 7 6H21L17 2M21 6L17 9M21 12V14Q21 18 17 18H3L7 22M3 18L7 15M10 11L12 9.5V14.5"
            }
            "speaker" => "M2 9H6L12 4V20L6 15H2ZM16 8Q20 12 16 16M19 5Q25 12 19 19",
            "mute" => "M2 9H6L12 4V20L6 15H2ZM16 9L22 15M22 9L16 15",
            "plus" => "M4 12H20M12 4V20",
            "close" => "M5 5L19 19M19 5L5 19",
            "minus" => "M5 12H19",
            "max" => "M5 5H19V19H5Z",
            "arrows" => "M6 9L12 3L18 9M6 15L12 21L18 15",
            "waves" => "M2 10V14M6 6V18M10 2V22M14 8V16M18 4V20M22 10V14",
            "expand" => "M3 9V3H9M15 3H21V9M21 15V21H15M9 21H3V15",
            "shrink" => "M3 9H9V3M15 3V9H21M21 15H15V21M9 21V15H3",
            "right" => "M9 5L16 12L9 19",
            "up" => "M12 21V3M4 11L12 3L20 11",
            "folder" => "M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z",
            "music" => {
                "M9 17V5L21 3V15M9 17A3.5 3 0 1 1 2 17A3.5 3 0 1 1 9 17M21 15A3.5 3 0 1 1 14 15A3.5 3 0 1 1 21 15"
            }
            "search" => "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21",
            _ => return Ok(None),
        };
        let style = if matches!(name, "play" | "pause" | "next" | "prev" | "mark") {
            "fill='black'"
        } else {
            "fill='none' stroke='black' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'"
        };
        Ok(Some(Cow::Owned(format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{path}' {style}/></svg>").into_bytes())))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
