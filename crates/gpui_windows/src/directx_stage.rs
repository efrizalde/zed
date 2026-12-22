//! Koko: draws the window into a surface of another compositor, the one whose visuals (embedded web pages) are composed
//! over it.
//!
//! A swap chain and a visual tree are shown by two independent paths: a frame and the page that belongs on it land a
//! display frame or more apart whenever the GPU is busy, which shows as the page sliding over its row while scrolling.
//! A drawing surface is part of its compositor's commit, so the window's frame and every visual moved in the same turn
//! of the UI thread appear together, once the GPU has finished the frame.
use anyhow::{Context, Result};
use gpui_util::ResultExt;
use windows::{
    Foundation::Size,
    Graphics::{
        DirectX::{DirectXAlphaMode, DirectXPixelFormat},
        SizeInt32,
    },
    UI::Composition::{
        CompositionDrawingSurface, CompositionStretch, ContainerVisual, SpriteVisual,
    },
    Win32::{
        Foundation::POINT,
        Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D},
        System::WinRT::Composition::{ICompositionDrawingSurfaceInterop, ICompositorInterop},
    },
    core::{IUnknown, Interface},
};
use windows_numerics::Vector2;

pub(crate) struct CompositionStage {
    root: ContainerVisual,
    sprite: SpriteVisual,
    surface: CompositionDrawingSurface,
    size: (u32, u32),
    /// Frames drawn so far; the swap chain leaves the screen with the second (`DirectXRenderer::present`).
    pub(crate) frames: u64,
}

impl CompositionStage {
    /// Below every visual already in `root`, a `ContainerVisual` at the window's client origin.
    pub(crate) fn new(root: &IUnknown, device: &ID3D11Device, size: (u32, u32)) -> Result<Self> {
        let root: ContainerVisual = root.cast().context("the root is not a ContainerVisual")?;
        let compositor = root.Compositor()?;
        let graphics = unsafe {
            compositor
                .cast::<ICompositorInterop>()?
                .CreateGraphicsDevice(device)?
        };
        let surface = graphics.CreateDrawingSurface(
            Size {
                Width: size.0 as f32,
                Height: size.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.)?;
        brush.SetVerticalAlignmentRatio(0.)?;
        let sprite = compositor.CreateSpriteVisual()?;
        sprite.SetBrush(&brush)?;
        sprite.SetSize(Vector2 {
            X: size.0 as f32,
            Y: size.1 as f32,
        })?;
        root.Children()?.InsertAtBottom(&sprite)?;
        Ok(Self {
            root,
            sprite,
            surface,
            size,
            frames: 0,
        })
    }

    pub(crate) fn is_for(&self, root: &IUnknown) -> bool {
        root.cast::<ContainerVisual>()
            .is_ok_and(|root| root == self.root)
    }

    /// Copies a finished frame. It is shown with the compositor's next commit, at the end of this turn.
    pub(crate) fn draw(
        &mut self,
        context: &ID3D11DeviceContext,
        frame: &ID3D11Texture2D,
        size: (u32, u32),
    ) -> Result<()> {
        let interop: ICompositionDrawingSurfaceInterop = self.surface.cast()?;
        if size != self.size {
            self.surface.Resize(SizeInt32 {
                Width: size.0 as i32,
                Height: size.1 as i32,
            })?;
            self.sprite.SetSize(Vector2 {
                X: size.0 as f32,
                Y: size.1 as f32,
            })?;
            self.size = size;
        }
        let mut offset = POINT::default();
        unsafe {
            let target: ID3D11Texture2D = interop.BeginDraw(None, &mut offset)?;
            context.CopySubresourceRegion(
                &target,
                0,
                offset.x as u32,
                offset.y as u32,
                0,
                frame,
                0,
                None,
            );
            interop.EndDraw()?;
        }
        self.frames += 1;
        Ok(())
    }
}

impl Drop for CompositionStage {
    fn drop(&mut self) {
        self.root
            .Children()
            .and_then(|children| children.Remove(&self.sprite))
            .log_err();
    }
}
