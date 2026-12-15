//! Contact sheet: camera views at chosen times plus a labelled plan and elevation with
//! the camera position and field of view drawn in, composed into one image.

use std::collections::BTreeMap;

use vektoris_scene::{NodeId, Scene};

use crate::context::GpuContext;
use crate::error::RenderError;
use crate::renderer::{Renderer, Shading};

/// Options of [`render_contact_sheet`].
#[derive(Debug, Clone, PartialEq)]
pub struct ContactSheetOptions {
    /// Width of each panel in pixels. Default 480.
    pub cell_width_px: u32,
    /// Shading of all panels. Default `Shading::Flat`.
    pub shading: Shading,
    /// Draw object labels on plan and elevation. Default true.
    pub labels: bool,
}

impl Default for ContactSheetOptions {
    /// Cell width 480 px, flat shading, labels on.
    fn default() -> Self {
        todo!()
    }
}

/// One camera panel: the scene evaluated at `time_s`.
#[derive(Debug, Clone, Copy)]
pub struct SheetFrame<'a> {
    /// Shot time of this panel in seconds (shown in the caption).
    pub time_s: f64,
    /// The scene evaluated at `time_s`.
    pub scene: &'a Scene,
}

/// What a panel of the contact sheet shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelKind {
    /// The shot camera view at `time_s` seconds.
    Camera {
        /// Shot time of this panel in seconds.
        time_s: f64,
    },
    /// Top-down plan (north = −Z up) with labels and the camera marker.
    Plan,
    /// Side elevation seen from +X (−Z right) with labels and the camera marker.
    Elevation,
}

/// One panel of a contact sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// What the panel shows.
    pub kind: PanelKind,
    /// Left edge of the panel image in the sheet, pixels.
    pub x_px: u32,
    /// Top edge of the panel image in the sheet, pixels.
    pub y_px: u32,
    /// The panel image (plan and elevation include their overlays).
    pub image: image::RgbaImage,
}

/// A composed contact sheet and its panels.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactSheet {
    /// The whole sheet.
    pub image: image::RgbaImage,
    /// Every panel in layout order: camera panels in frame order, then plan, then
    /// elevation.
    pub panels: Vec<Panel>,
}

/// Renders a contact sheet: one camera panel per frame, plus a plan and an elevation of
/// `frames[0].scene` with object labels (`objects`: shot object ID → group node) and the
/// camera marker. `aspect` is the shot's output `width_px / height_px`.
///
/// # Errors
/// [`RenderError::NoFrames`] if `frames` is empty; [`RenderError::InvalidSize`] for a
/// non-finite or non-positive `aspect` or an invalid cell size; other [`RenderError`]s
/// from rendering.
pub fn render_contact_sheet(
    renderer: &mut Renderer,
    ctx: &GpuContext,
    frames: &[SheetFrame<'_>],
    objects: &BTreeMap<String, NodeId>,
    aspect: f32,
    options: &ContactSheetOptions,
) -> Result<ContactSheet, RenderError> {
    let _ = (renderer, ctx, frames, objects, aspect, options);
    todo!()
}
