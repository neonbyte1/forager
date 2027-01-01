//! What is open over a running game, and whom it keeps from acting.

use forager_sim::Map;
use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::camera::{self, Sight};
use crate::craft_panel::Panel;
use crate::options::ConfigMenu;
use crate::panels;
use crate::placement::Placement;
use crate::player_menu::{PlayerMenu, Tab};
use crate::session::Shown;
use crate::skill_grid::SkillGrid;
use crate::socket_panel::SocketPanel;

/// Chests nearer than this draw the camera's eye.
const CHEST_SIGHT: f32 = 128.0;

/// What is open over the game.
#[derive(Default)]
pub struct Screens {
    pub menu: Option<PlayerMenu>,
    /// The options, while the menu shows their tab.
    pub config: Option<ConfigMenu>,
    pub skills: Option<SkillGrid>,
    pub craft: Option<Panel>,
    /// The ghost being placed, and whose it is.
    pub placing: Option<(Placement, usize)>,
    /// The shrine or altar whose boons are shown, and the socket or statue an item
    /// is being chosen for, both to the first player.
    pub boons: Option<BoonPanel>,
    pub offering: Option<SocketPanel>,
    /// A panel of `objSocketMenu` or the wardrobe was backed out of, which is
    /// heard.
    pub dismissed: bool,
    /// A market, vault, slot machine, spirit orb or fuel screen.
    pub panel: Option<panels::Panel>,
    /// Something got is being shown, which everybody waits for.
    pub showing: bool,
    /// Which local players a dialogue box or question holds.
    pub talking: [bool; 2],
    /// A local player who could not pay a slot machine just now.
    pub broke: Option<usize>,
}

impl Screens {
    /// The local player whom something open keeps from acting.
    pub fn busy(&self, player: usize) -> bool {
        self.showing
            || self.talking.get(player) == Some(&true)
            || self.skills.is_some() && player == 0
            || self.menu.as_ref().is_some_and(|menu| menu.player == player)
            || self
                .craft
                .as_ref()
                .is_some_and(|craft| craft.player == player)
            || self.placing.as_ref().is_some_and(|(_, by)| *by == player)
            || self
                .panel
                .as_ref()
                .is_some_and(|panel| panel.player == player)
            || player == 0 && (self.boons.is_some() || self.offering.is_some())
    }

    /// Whether the mouse belongs to something open.
    pub fn pointing(&self) -> bool {
        self.menu.is_some()
            || self.skills.is_some()
            || self.craft.is_some()
            || self.placing.is_some()
            || self.boons.is_some()
            || self.offering.is_some()
            || self.panel.is_some()
    }

    /// The local player the front screen belongs to.
    pub fn owner(&self) -> usize {
        if self.skills.is_some() {
            return 0;
        }

        self.panel
            .as_ref()
            .map(|panel| panel.player)
            .or_else(|| self.craft.as_ref().map(|craft| craft.player))
            .or_else(|| self.placing.as_ref().map(|&(_, by)| by))
            .or_else(|| self.menu.as_ref().map(|menu| menu.player))
            .unwrap_or(0)
    }

    /// Whether a pad moves a cursor over what is open. The other screens take its
    /// directions themselves.
    pub fn wants_cursor(&self) -> bool {
        if self.skills.is_some() || self.placing.is_some() {
            return false;
        }

        self.panel.is_some()
            || self.craft.is_some()
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.tab != Tab::Settings)
    }

    /// Whether Esc belongs to the options, which wait for a key.
    fn rebinding(&self) -> bool {
        self.config.as_ref().is_some_and(ConfigMenu::rebinding)
    }

    /// Esc or `B`: closes what is in front, else opens the menu of `player`.
    pub fn escape(&mut self, player: usize) {
        // A spirit orb has to be spent, and a signpost keeps what was typed.
        let forced = self.panel.as_ref().is_some_and(|panel| {
            matches!(panel.screen, panels::Screen::Orb | panels::Screen::Sign(_))
        });

        if self.showing || self.rebinding() || forced {
            return;
        }

        if let Some(panel) = self.panel.take() {
            self.dismissed |= matches!(
                panel.screen,
                panels::Screen::Donate { .. } | panels::Screen::Wardrobe(_)
            );

            return;
        }

        if self.placing.take().is_some() {
            // Back to the list it was chosen from.
        } else if let Some(skills) = &mut self.skills {
            if skills.back() {
                self.skills = None;
            }
        } else if let Some(menu) = &mut self.menu {
            if menu.back() {
                self.menu = None;
            }
        } else if self.offering.take().is_some() {
            self.dismissed = true;
        } else if self.craft.take().is_none() && self.boons.take().is_none() {
            self.menu = Some(PlayerMenu::open(player));
        }
    }
}

/// What the camera looks at.
pub fn sight(
    players: &[Shown],
    map: &Map,
    screens: &Screens,
    sign: Option<Vec2>,
    mouse: Option<Vec2>,
    (indoors, zoom): (bool, f32),
) -> Sight {
    let mut local = players.iter().filter(|player| player.local);
    let first = local.next().map_or(Vec2::ZERO, |player| player.position);
    let region = map.region(first);
    let together: Vec<Vec2> = std::iter::once(first)
        .chain(local.map(|player| player.position))
        .filter(|&position| region.contains(position))
        .collect();
    let player = together.iter().sum::<Vec2>() / together.len() as f32;
    let placing = screens
        .placing
        .as_ref()
        .map(|(placement, _)| placement.centre());
    let chest = || {
        map.objects()
            .iter()
            .filter(|object| object.name.starts_with("objTreasureChest"))
            .map(|object| object.position)
            .find(|at| at.distance(player) <= CHEST_SIGHT)
    };
    let tab = screens.menu.as_ref().map(|menu| menu.tab);
    let zoom = if indoors {
        camera::ROOM_ZOOM
    } else {
        match tab {
            Some(Tab::Build) if placing.is_some() => camera::PLACING_ZOOM,
            Some(Tab::Build) => camera::BUILD_ZOOM,
            Some(Tab::Land) => camera::LAND_ZOOM,
            _ => zoom,
        }
    };

    Sight {
        player,
        other: placing.or(sign).or_else(chest),
        mouse,
        zoom,
    }
}
