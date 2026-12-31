//! The bar itself: one long piece of glass under all the groups.
use crate::layout;
use crate::liquid::{bake, Cut, Strip};
use crate::skin;
use crate::state::State;
use crate::surface::{px, Cx};
use smooth_compose::play::Carrier;
use smooth_compose::{Bitmap, Glass, Layer, Shape};
use smooth_core::config::{Edge, Material};
use smooth_core::{rect, Rect};
use smooth_motion::Spring;
use smooth_platform::image::Pixels;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector3;

pub struct Slab {
    glass: Glass,
    pub carrier: Carrier,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// The glass worked out from the wallpaper: with its edges, and under it without them as long as the screen, for
    /// the moments when the bar is wider than it is going to be.
    lens: (ContainerVisual, Layer),
    flat: Layer,
    cuts: Option<[Cut; 2]>,
    /// The wallpaper has moved since the flat glass was made. Nobody sees that until the bar changes its size.
    behind: bool,
}

fn paint(l: &Layer, p: Pixels) -> Result<()> {
    let b = Bitmap::new(p.w, p.h, p.bgra);
    l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(&b, p.area(), 0.0, 1.0))
}

impl Slab {
    pub fn new(cx: &Cx, overlay: (f32, f32), r: Rect) -> Result<Slab> {
        let glass = Glass::new(cx.gfx, overlay)?;
        glass.set_anchor(0.5, if cx.st.cfg.bar.edge == Edge::Bottom { 1.0 } else { 0.0 })?;
        let carrier = Carrier::new(cx.gfx, &glass)?;
        let lens = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
        let flat = cx.gfx.layer()?;
        lens.0.Children()?.InsertAtTop(&lens.1.visual)?;
        glass.content.Children()?.InsertAtBottom(&flat.visual)?;
        glass.content.Children()?.InsertAtTop(&lens.0)?;
        glass.show()?;
        let mut s = Slab { glass, carrier, rect: r, lens, flat, cuts: None, behind: false };
        s.restyle(cx)?;
        s.go(cx, r, None, None)?;
        Ok(s)
    }
    /// Colours or the wallpaper changed.
    pub fn restyle(&mut self, cx: &Cx) -> Result<()> {
        self.cuts = None;
        self.glass.style(cx.style, &skin::glass(cx.st))
    }
    fn radius(st: &State, r: Rect) -> f32 {
        layout::radius(st).min(r.h / 2.0)
    }
    /// `strip`: the wallpaper behind it, if the glass is to be worked out from that.
    pub fn go(&mut self, cx: &Cx, r: Rect, spring: Option<Spring>, strip: Option<&Strip>) -> Result<()> {
        self.rect = r;
        let k = cx.scale;
        let shape = Shape { rect: px(r, k), radius: Self::radius(cx.st, r) * k };
        self.bake(cx, shape, strip)?;
        self.glass.move_to(shape, spring)
    }
    pub fn cut(&self) -> Option<Cut> {
        self.cuts.map(|c| c[0])
    }
    /// The same glass in front of a wallpaper that has moved.
    pub fn scenery(&mut self, cut: Cut, p: Pixels) -> Result<()> {
        // Glass that was cut anew in the meantime has seen the newest picture already.
        if self.cut() == Some(cut) {
            self.behind = true;
            paint(&self.lens.1, p)?;
        }
        Ok(())
    }
    fn bake(&mut self, cx: &Cx, s: Shape, strip: Option<&Strip>) -> Result<()> {
        let strip = strip.filter(|_| cx.st.cfg.bar.material != Material::Clear);
        self.lens.0.SetIsVisible(strip.is_some())?;
        self.flat.visual.SetIsVisible(strip.is_some())?;
        let Some(strip) = strip else {
            self.cuts = None;
            return Ok(());
        };
        let whole = rect(0.0, s.rect.y, strip.px.w as f32, s.rect.h);
        let cuts = [skin::cut(cx.st, s.rect, s.radius, cx.scale, false), skin::cut(cx.st, whole, 0.0, cx.scale, true)];
        let was = self.cuts.replace(cuts);
        let anew = was.is_none_or(|w| w[0] != cuts[0]);
        if was.is_none_or(|w| w[1] != cuts[1]) || self.flat.stale() || anew && self.behind {
            self.behind = false;
            paint(&self.flat, bake(strip, &cuts[1]))?;
            self.flat.visual.SetOffset(Vector3 { X: whole.x, Y: whole.y, Z: 0.0 })?;
        }
        if anew || self.lens.1.stale() {
            paint(&self.lens.1, bake(strip, &cuts[0]))?;
            self.glass.pin(&self.lens.0, s.rect.w, s.rect.h)?;
        }
        Ok(())
    }
}
