package dev.harrison.panellibgpui.mixin;

import com.mojang.blaze3d.TracyFrameCapture;
import com.mojang.blaze3d.platform.Window;
import com.mojang.blaze3d.systems.RenderSystem;
import dev.harrison.panellibgpui.Overlay;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * HEAD of flipFrame: Minecraft has already blitted the finished frame to FBO 0 and has not swapped yet,
 * so the gpui overlay is drawn on top of exactly what gets presented (same hook as ImGui panel-lib).
 */
@Mixin(RenderSystem.class)
public class RenderSystemMixin {
    @Inject(method = "flipFrame", at = @At("HEAD"), require = 1)
    private static void panellibGpui$render(Window window, TracyFrameCapture capture, CallbackInfo ci) {
        Overlay.render();
    }
}
