package dev.harrison.panellibgpui.mixin;

import dev.harrison.panellibgpui.Overlay;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
//? if >=26.2 {
/*import com.mojang.blaze3d.opengl.GlSurface;
*///?} else {
import com.mojang.blaze3d.TracyFrameCapture;
import com.mojang.blaze3d.systems.RenderSystem;
//?}
//? if >=1.21.9 && <26.1 {
import com.mojang.blaze3d.platform.Window;
//?}

/**
 * Draws the overlay right before the frame is presented: Minecraft has already blitted the finished frame to the
 * default framebuffer and has not swapped yet, so the overlay lands on exactly what gets presented. Up to 26.1 that
 * point is RenderSystem.flipFrame; from 26.2 it is the OpenGL surface's present().
 */
//? if >=26.2 {
/*@Mixin(GlSurface.class)
*///?} else {
@Mixin(RenderSystem.class)
//?}
public class PresentMixin {
    //? if >=26.2 {
    /*@Inject(method = "present", at = @At("HEAD"), require = 1)
    private void panellibGpui$render(CallbackInfo ci) {
        Overlay.render();
    }
    *///?} else if >=26.1 {
    /*@Inject(method = "flipFrame", at = @At("HEAD"), require = 1)
    private static void panellibGpui$render(TracyFrameCapture capture, CallbackInfo ci) {
        Overlay.render();
    }
    *///?} else if >=1.21.9 {
    @Inject(method = "flipFrame", at = @At("HEAD"), require = 1)
    private static void panellibGpui$render(Window window, TracyFrameCapture capture, CallbackInfo ci) {
        Overlay.render();
    }
    //?} else {
    /*@Inject(method = "flipFrame", at = @At("HEAD"), require = 1)
    private static void panellibGpui$render(long window, TracyFrameCapture capture, CallbackInfo ci) {
        Overlay.render();
    }
    *///?}
}
