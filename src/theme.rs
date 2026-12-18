use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub bg: Color,
    pub surface: Color,
    pub elevated: Color,
    pub header_bg: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub cyan: Color,
    pub teal: Color,
    pub mauve: Color,
    pub peach: Color,
    pub border: Color,
    pub selection: Color,
    pub highlight_bg: Color,
    pub highlight_fg: Color,
    pub track: Color,
    pub focus: Color,
    pub dim_border: Color,
    pub overlay: Color,
}

impl Theme {
    pub fn header(&self) -> Style {
        Style::default().fg(self.text).bg(self.header_bg)
    }
}

pub struct BuiltinTheme {
    pub id: &'static str,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub rain: bool,
    pub colors: Theme,
}

const THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        id: "dark",
        name: "Dusk",
        aliases: &["dusk"],
        rain: false,
        colors: Theme {
            bg: Color::Rgb(22, 22, 30),
            surface: Color::Rgb(26, 27, 38),
            elevated: Color::Rgb(36, 40, 59),
            header_bg: Color::Rgb(15, 16, 24),
            text: Color::Rgb(192, 202, 245),
            muted: Color::Rgb(154, 165, 206),
            faint: Color::Rgb(86, 95, 137),
            accent: Color::Rgb(122, 162, 247),
            accent_fg: Color::Rgb(22, 22, 30),
            cyan: Color::Rgb(125, 207, 255),
            teal: Color::Rgb(115, 218, 202),
            mauve: Color::Rgb(187, 154, 247),
            peach: Color::Rgb(255, 158, 100),
            border: Color::Rgb(59, 66, 97),
            selection: Color::Rgb(41, 52, 98),
            highlight_bg: Color::Rgb(224, 175, 104),
            highlight_fg: Color::Rgb(26, 27, 38),
            track: Color::Rgb(41, 46, 66),
            focus: Color::Cyan,
            dim_border: Color::DarkGray,
            overlay: Color::Rgb(26, 27, 38),
        },
    },
    BuiltinTheme {
        id: "nord",
        name: "Nord",
        aliases: &[],
        rain: false,
        colors: Theme {
            bg: Color::Rgb(46, 52, 64),
            surface: Color::Rgb(59, 66, 82),
            elevated: Color::Rgb(67, 76, 94),
            header_bg: Color::Rgb(36, 41, 51),
            text: Color::Rgb(216, 222, 233),
            muted: Color::Rgb(176, 186, 202),
            faint: Color::Rgb(94, 109, 130),
            accent: Color::Rgb(136, 192, 208),
            accent_fg: Color::Rgb(36, 41, 51),
            cyan: Color::Rgb(143, 188, 187),
            teal: Color::Rgb(163, 190, 140),
            mauve: Color::Rgb(180, 142, 173),
            peach: Color::Rgb(208, 135, 112),
            border: Color::Rgb(76, 86, 106),
            selection: Color::Rgb(76, 86, 106),
            highlight_bg: Color::Rgb(235, 203, 139),
            highlight_fg: Color::Rgb(46, 52, 64),
            track: Color::Rgb(67, 76, 94),
            focus: Color::Rgb(136, 192, 208),
            dim_border: Color::Rgb(76, 86, 106),
            overlay: Color::Rgb(59, 66, 82),
        },
    },
    BuiltinTheme {
        id: "ocean",
        name: "Ocean",
        aliases: &[],
        rain: false,
        colors: Theme {
            bg: Color::Rgb(13, 27, 42),
            surface: Color::Rgb(16, 36, 54),
            elevated: Color::Rgb(22, 50, 72),
            header_bg: Color::Rgb(8, 18, 30),
            text: Color::Rgb(214, 232, 240),
            muted: Color::Rgb(150, 184, 198),
            faint: Color::Rgb(80, 120, 140),
            accent: Color::Rgb(72, 202, 228),
            accent_fg: Color::Rgb(8, 18, 30),
            cyan: Color::Rgb(144, 224, 239),
            teal: Color::Rgb(0, 190, 170),
            mauve: Color::Rgb(170, 160, 230),
            peach: Color::Rgb(255, 183, 120),
            border: Color::Rgb(40, 80, 100),
            selection: Color::Rgb(20, 70, 100),
            highlight_bg: Color::Rgb(255, 214, 120),
            highlight_fg: Color::Rgb(13, 27, 42),
            track: Color::Rgb(22, 50, 72),
            focus: Color::Rgb(72, 202, 228),
            dim_border: Color::Rgb(40, 80, 100),
            overlay: Color::Rgb(16, 36, 54),
        },
    },
    BuiltinTheme {
        id: "ember",
        name: "Ember",
        aliases: &["gruvbox"],
        rain: false,
        colors: Theme {
            bg: Color::Rgb(40, 40, 40),
            surface: Color::Rgb(50, 48, 47),
            elevated: Color::Rgb(60, 56, 54),
            header_bg: Color::Rgb(29, 32, 33),
            text: Color::Rgb(235, 219, 178),
            muted: Color::Rgb(189, 174, 147),
            faint: Color::Rgb(146, 131, 116),
            accent: Color::Rgb(250, 189, 47),
            accent_fg: Color::Rgb(40, 40, 40),
            cyan: Color::Rgb(131, 165, 152),
            teal: Color::Rgb(142, 192, 124),
            mauve: Color::Rgb(211, 134, 155),
            peach: Color::Rgb(254, 128, 25),
            border: Color::Rgb(102, 92, 84),
            selection: Color::Rgb(80, 73, 69),
            highlight_bg: Color::Rgb(250, 189, 47),
            highlight_fg: Color::Rgb(40, 40, 40),
            track: Color::Rgb(60, 56, 54),
            focus: Color::Rgb(254, 128, 25),
            dim_border: Color::Rgb(102, 92, 84),
            overlay: Color::Rgb(50, 48, 47),
        },
    },
    BuiltinTheme {
        id: "paper",
        name: "Paper",
        aliases: &["light"],
        rain: false,
        colors: Theme {
            bg: Color::Rgb(250, 246, 240),
            surface: Color::Rgb(255, 252, 247),
            elevated: Color::Rgb(236, 228, 216),
            header_bg: Color::Rgb(236, 228, 216),
            text: Color::Rgb(40, 36, 32),
            muted: Color::Rgb(90, 80, 70),
            faint: Color::Rgb(140, 128, 114),
            accent: Color::Rgb(176, 72, 40),
            accent_fg: Color::Rgb(255, 248, 240),
            cyan: Color::Rgb(20, 100, 140),
            teal: Color::Rgb(20, 120, 100),
            mauve: Color::Rgb(120, 60, 140),
            peach: Color::Rgb(180, 90, 30),
            border: Color::Rgb(180, 170, 155),
            selection: Color::Rgb(220, 200, 170),
            highlight_bg: Color::Rgb(255, 214, 120),
            highlight_fg: Color::Rgb(40, 30, 10),
            track: Color::Rgb(220, 210, 196),
            focus: Color::Blue,
            dim_border: Color::Rgb(180, 170, 155),
            overlay: Color::Rgb(255, 252, 247),
        },
    },
    BuiltinTheme {
        id: "matrix",
        name: "Matrix",
        aliases: &["green"],
        rain: true,
        colors: Theme {
            bg: Color::Black,
            surface: Color::Black,
            elevated: Color::Black,
            header_bg: Color::Black,
            text: Color::Rgb(236, 255, 236),
            muted: Color::Rgb(190, 255, 200),
            faint: Color::Rgb(140, 235, 160),
            accent: Color::Rgb(190, 255, 110),
            accent_fg: Color::Black,
            cyan: Color::Rgb(220, 255, 230),
            teal: Color::Rgb(160, 255, 180),
            mauve: Color::Rgb(210, 255, 170),
            peach: Color::Rgb(230, 255, 150),
            border: Color::Rgb(80, 220, 110),
            selection: Color::Rgb(0, 110, 40),
            highlight_bg: Color::Rgb(190, 255, 110),
            highlight_fg: Color::Black,
            track: Color::Rgb(0, 70, 28),
            focus: Color::Rgb(190, 255, 120),
            dim_border: Color::Rgb(40, 180, 80),
            overlay: Color::Rgb(0, 22, 8),
        },
    },
    BuiltinTheme {
        id: "contrast",
        name: "Contrast",
        aliases: &["high-contrast", "high_contrast"],
        rain: false,
        colors: Theme {
            bg: Color::Black,
            surface: Color::Black,
            elevated: Color::Rgb(20, 20, 20),
            header_bg: Color::Black,
            text: Color::White,
            muted: Color::Rgb(230, 230, 230),
            faint: Color::Rgb(190, 190, 190),
            accent: Color::Cyan,
            accent_fg: Color::Black,
            cyan: Color::LightCyan,
            teal: Color::Green,
            mauve: Color::Magenta,
            peach: Color::Yellow,
            border: Color::Gray,
            selection: Color::Blue,
            highlight_bg: Color::Yellow,
            highlight_fg: Color::Black,
            track: Color::DarkGray,
            focus: Color::Cyan,
            dim_border: Color::DarkGray,
            overlay: Color::Black,
        },
    },
];

pub fn all() -> &'static [BuiltinTheme] {
    THEMES
}

pub fn resolve(id: &str) -> &'static BuiltinTheme {
    let needle = id.trim().to_ascii_lowercase();
    THEMES
        .iter()
        .find(|theme| theme.id == needle || theme.aliases.contains(&needle.as_str()))
        .unwrap_or(&THEMES[0])
}

pub fn colors(id: &str) -> &'static Theme {
    &resolve(id).colors
}

pub fn rains(id: &str) -> bool {
    resolve(id).rain
}

pub fn index_of(id: &str) -> usize {
    let current = resolve(id);
    THEMES
        .iter()
        .position(|theme| theme.id == current.id)
        .unwrap_or(0)
}

pub fn next_id(id: &str) -> &'static str {
    let index = index_of(id);
    THEMES[(index + 1) % THEMES.len()].id
}

pub fn metric_color(pct: u64) -> Color {
    if pct >= 90 {
        Color::Red
    } else if pct >= 70 {
        Color::Yellow
    } else {
        Color::Green
    }
}

pub fn is_bad(status: &str) -> bool {
    let value = status.to_ascii_lowercase();
    value.contains("crash")
        || value.contains("error")
        || value.contains("fail")
        || value.contains("oom")
        || value.contains("imagepull")
        || value.contains("errimage")
        || value.contains("invalid")
        || value.contains("evict")
        || value.contains("notready")
        || value == "failed"
}

pub fn is_warn(status: &str) -> bool {
    let value = status.to_ascii_lowercase();
    value.contains("pending")
        || value.contains("creating")
        || value.contains("terminat")
        || value.contains("init")
        || value.contains("waiting")
        || value.contains("schedulingdisabled")
}

pub fn is_good(status: &str) -> bool {
    matches!(
        status,
        "Running" | "Ready" | "Succeeded" | "Active" | "Bound" | "Completed"
    ) || status.starts_with("Ready,")
}

pub fn status_style(status: &str) -> Style {
    if is_bad(status) {
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
    } else if is_warn(status) {
        Style::default().fg(Color::Yellow)
    } else if is_good(status) {
        Style::default().fg(Color::Green)
    } else {
        Style::default().fg(Color::Gray)
    }
}

pub fn ready_style(ready: &str) -> Style {
    let mut parts = ready.split('/');
    let left = parts.next().and_then(|part| part.parse::<i32>().ok());
    let right = parts.next().and_then(|part| part.parse::<i32>().ok());
    if left.is_some() && left == right && left.unwrap_or(0) > 0 {
        Style::default().fg(Color::Green)
    } else {
        Style::default().fg(Color::Yellow)
    }
}
