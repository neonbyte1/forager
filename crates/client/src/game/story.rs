//! What the game's frame does for the story: people, fading things and the end of
//! a timed run.

use forager_sim::World;
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

