//! `springshot`: render an iOS Home Screen from a JSON scene. No simulator,
//! no browser. See `docs/CLI.md`.
#![forbid(unsafe_code)]

mod assets;
mod catalog;
mod flatten;
mod icons;
mod list;
mod net;
mod overrides;
mod render;
mod statusbar;
mod widget;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Exit codes: 0 ok, 1 some icon downloads failed, 2 usage, 3 invalid scene,
/// 4 render failure, 5 I/O.
#[derive(Debug)]
pub struct Failure {
    pub code: u8,
    pub message: String,
}

impl Failure {
    pub fn usage(m: impl Into<String>) -> Failure {
        Failure { code: 2, message: m.into() }
    }
    pub fn scene(m: impl Into<String>) -> Failure {
        Failure { code: 3, message: m.into() }
    }
    pub fn render(m: impl Into<String>) -> Failure {
        Failure { code: 4, message: m.into() }
    }
    pub fn io(m: impl Into<String>) -> Failure {
        Failure { code: 5, message: m.into() }
    }
}

#[derive(Parser)]
#[command(
    name = "springshot",
    version,
    about = "Render an iOS Home Screen from a JSON scene to PNG/SVG. No simulator, no browser.",
    after_help = "Exit codes: 0 ok, 1 some icon downloads failed, 2 usage, 3 invalid scene, 4 render failure, 5 I/O.\nDocs: docs/CLI.md (commands), docs/SCENE.md (scene format)."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render a scene to PNG (and/or SVG)
    Render(RenderArgs),
    /// Manage real App Store icon artwork
    Icons {
        #[command(subcommand)]
        command: IconsCommand,
    },
    /// List what the renderer knows: apps, devices, wallpapers, widgets
    List(ListArgs),
    /// Render one widget on a neutral backdrop
    Widget(WidgetArgs),
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AppearanceArg {
    Light,
    Dark,
}

impl AppearanceArg {
    pub fn as_str(self) -> &'static str {
        match self {
            AppearanceArg::Light => "light",
            AppearanceArg::Dark => "dark",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StyleArg {
    Ios26,
    Ios18,
}

impl StyleArg {
    pub fn as_str(self) -> &'static str {
        match self {
            StyleArg::Ios26 => "ios26",
            StyleArg::Ios18 => "ios18",
        }
    }
}

/// `--icons`: which variant of every app icon is drawn (`icons.appearance`).
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum IconsArg {
    /// The normal icons
    Light,
    /// The dark variants
    Dark,
    /// Light or dark, following the appearance
    Auto,
    /// One-colour glyphs on dark tiles (see --tint)
    Tinted,
}

impl IconsArg {
    pub fn as_str(self) -> &'static str {
        match self {
            IconsArg::Light => "light",
            IconsArg::Dark => "dark",
            IconsArg::Auto => "auto",
            IconsArg::Tinted => "tinted",
        }
    }
}

/// `--icon-size`: the Home Screen icon size switch (`icons.size`).
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum IconSizeArg {
    /// Normal icons with labels
    Regular,
    /// Bigger icons, no labels
    Large,
}

impl IconSizeArg {
    pub fn as_str(self) -> &'static str {
        match self {
            IconSizeArg::Regular => "regular",
            IconSizeArg::Large => "large",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SizeArg {
    Small,
    Medium,
    Large,
}

#[derive(Args)]
pub struct RenderArgs {
    /// Scene JSON file, or - for stdin
    pub scene: String,
    /// PNG to write (- for stdout)
    #[arg(short, long, value_name = "OUT.png")]
    pub output: Option<PathBuf>,
    /// Also write the SVG the PNG is rasterized from
    #[arg(long, value_name = "OUT.svg")]
    pub svg: Option<PathBuf>,
    /// Convert text to paths in the --svg output (renders the same in any viewer)
    #[arg(long, requires = "svg")]
    pub flatten_text: bool,
    /// Override the scene's device (see `springshot list devices`)
    #[arg(long, value_name = "ID")]
    pub device: Option<String>,
    /// Override the scene's appearance
    #[arg(long, value_enum)]
    pub appearance: Option<AppearanceArg>,
    /// Override the scene's style
    #[arg(long, value_enum)]
    pub style: Option<StyleArg>,
    /// Override the scene's date and time, e.g. 2026-06-09T09:41
    #[arg(long, value_name = "ISO")]
    pub now: Option<String>,
    /// Override the wallpaper: a preset id, a #hex colour, or an image file
    #[arg(long, value_name = "PRESET|IMAGE", help_heading = "Wallpaper")]
    pub wallpaper: Option<String>,
    /// Blur the wallpaper by this many points (0 = sharp), like the iOS "Blur" option
    #[arg(long, value_name = "PT", value_parser = overrides::parse_blur, allow_negative_numbers = true, help_heading = "Wallpaper")]
    pub wallpaper_blur: Option<f64>,
    /// Darken the wallpaper: 0 (not at all) to 1 (black)
    #[arg(long, value_name = "0..1", value_parser = overrides::parse_dim, allow_negative_numbers = true, help_heading = "Wallpaper")]
    pub wallpaper_dim: Option<f64>,
    /// Icon theme: light, dark, auto (follows the appearance) or tinted
    #[arg(long, value_enum, value_name = "THEME", hide_possible_values = true, help_heading = "Icons")]
    pub icons: Option<IconsArg>,
    /// Icon size: regular (with labels) or large (bigger icons, no labels)
    #[arg(long, value_enum, value_name = "SIZE", hide_possible_values = true, help_heading = "Icons")]
    pub icon_size: Option<IconSizeArg>,
    /// Tint colour for tinted icons, e.g. '#ff9500' or ff9500 (implies --icons tinted)
    #[arg(long, value_name = "#HEX", value_parser = overrides::parse_tint, help_heading = "Icons")]
    pub tint: Option<String>,
    /// Draw no labels under icons and widgets
    #[arg(long, help_heading = "Icons")]
    pub no_labels: bool,
    /// Status bar time text, e.g. 9:41 (only the text; --now moves the clock everywhere)
    #[arg(long, value_name = "TEXT", value_parser = overrides::parse_label, help_heading = "Status bar")]
    pub time: Option<String>,
    /// 24-hour status bar clock: 21:41 instead of 9:41
    #[arg(long, help_heading = "Status bar")]
    pub hour24: bool,
    /// Battery level: a percentage 0-100 (35, 35%) or a fraction 0-1 (0.35). 20% or less is red
    #[arg(long, value_name = "LEVEL", value_parser = overrides::parse_battery, allow_negative_numbers = true, help_heading = "Status bar")]
    pub battery: Option<f64>,
    /// Show the battery as charging (green, with a bolt)
    #[arg(long, help_heading = "Status bar")]
    pub charging: bool,
    /// Show the percentage inside the battery
    #[arg(long, help_heading = "Status bar")]
    pub battery_percentage: bool,
    /// Cellular signal bars, 0-4
    #[arg(long, value_name = "0..4", value_parser = clap::value_parser!(u8).range(0..=4), allow_negative_numbers = true, help_heading = "Status bar")]
    pub signal: Option<u8>,
    /// Wi-Fi strength, 0-3 (0 hides the Wi-Fi symbol)
    #[arg(long, value_name = "0..3", value_parser = clap::value_parser!(u8).range(0..=3), allow_negative_numbers = true, help_heading = "Status bar")]
    pub wifi: Option<u8>,
    /// Cellular network name shown instead of Wi-Fi, e.g. 5G or LTE (sets Wi-Fi to 0 unless --wifi is given).
    /// Keep it short: beside the Dynamic Island (--frame) only about 4 characters fit
    #[arg(long, value_name = "TEXT", value_parser = overrides::parse_label, help_heading = "Status bar")]
    pub network: Option<String>,
    /// Draw the device frame (optionally a colour: --frame=silver)
    #[arg(long, value_name = "COLOR", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub frame: Option<String>,
    /// Extra font directory (repeatable), e.g. a folder holding SF Pro
    #[arg(long, value_name = "DIR")]
    pub font_dir: Vec<PathBuf>,
    /// Look for real app icons (<app-id>.png) here first
    #[arg(long, value_name = "DIR")]
    pub icons_dir: Option<PathBuf>,
    /// Allow http(s) image sources in the scene to be downloaded
    #[arg(long)]
    pub allow_net: bool,
}

#[derive(Subcommand)]
enum IconsCommand {
    /// Download App Store artwork into the icon cache
    Fetch(FetchArgs),
    /// Print the directories searched for real icons, in order
    Dirs,
}

#[derive(Args)]
pub struct FetchArgs {
    /// App ids from the catalog (see `springshot list apps`)
    pub apps: Vec<String>,
    /// Every catalog app that is on the App Store, except Apple's own (see --include-apple)
    #[arg(long)]
    pub all: bool,
    /// App Store storefront to ask first (two-letter country code); us, es, gb, de, fr are tried after it
    #[arg(long, default_value = "us")]
    pub country: String,
    /// Artwork size in pixels
    #[arg(long, default_value_t = 1024)]
    pub size: u32,
    /// Where to save (default: the user icon cache, see `springshot icons dirs`)
    #[arg(long, value_name = "DIR")]
    pub dir: Option<PathBuf>,
    /// Also fetch Apple's own apps that are on the App Store (Mail, Notes, Maps ...).
    /// Their drawn icons are used by default; render takes fetched ones only from --icons-dir
    #[arg(long)]
    pub include_apple: bool,
    /// Fetch the first App Store search hit for this name (needs --as)
    #[arg(long, value_name = "NAME")]
    pub search: Option<String>,
    /// Fetch the app with this bundle id (needs --as)
    #[arg(long, value_name = "BUNDLE_ID")]
    pub bundle_id: Option<String>,
    /// Fetch the app with this numeric App Store id (needs --as)
    #[arg(long, value_name = "N")]
    pub app_store_id: Option<u64>,
    /// The id to save a --search / --bundle-id / --app-store-id result under
    #[arg(long = "as", value_name = "ID")]
    pub as_id: Option<String>,
    /// Do not download icons that are already in the cache
    #[arg(long)]
    pub skip_existing: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ListWhat {
    Apps,
    Devices,
    Wallpapers,
    Widgets,
}

#[derive(Args)]
pub struct ListArgs {
    #[arg(value_enum)]
    pub what: ListWhat,
    /// Machine-readable output
    #[arg(long)]
    pub json: bool,
}

#[derive(Args)]
pub struct WidgetArgs {
    /// Widget kind (see `springshot list widgets`)
    pub kind: String,
    #[arg(long, value_enum, default_value = "small")]
    pub size: SizeArg,
    /// Widget parameters: a JSON file, - for stdin, or inline JSON ('{"city":"Madrid"}')
    #[arg(long, value_name = "FILE.json")]
    pub params: Option<String>,
    #[arg(long, value_enum, default_value = "light")]
    pub appearance: AppearanceArg,
    /// Date and time the widget shows, e.g. 2026-06-09T09:41
    #[arg(long, value_name = "ISO")]
    pub now: Option<String>,
    /// Device whose widget size is used
    #[arg(long, value_name = "ID", default_value = "iphone-17-pro")]
    pub device: String,
    /// Extra font directory (repeatable)
    #[arg(long, value_name = "DIR")]
    pub font_dir: Vec<PathBuf>,
    /// Only the widget, transparent outside its shape (no backdrop)
    #[arg(long)]
    pub bare: bool,
    /// PNG to write (- for stdout)
    #[arg(short, long, value_name = "OUT.png")]
    pub output: Option<PathBuf>,
    /// Also write the SVG
    #[arg(long, value_name = "OUT.svg")]
    pub svg: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        Command::Render(a) => render::run(a),
        Command::Icons { command: IconsCommand::Fetch(a) } => icons::fetch(a),
        Command::Icons { command: IconsCommand::Dirs } => {
            let dirs: String = assets::icon_search_dirs(None, None).iter().map(|d| format!("{}\n", d.display())).collect();
            render::write_stdout(dirs.as_bytes())
        }
        Command::List(a) => list::run(a),
        Command::Widget(a) => widget::run(a),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            eprintln!("error: {}", f.message);
            ExitCode::from(f.code)
        }
    }
}
