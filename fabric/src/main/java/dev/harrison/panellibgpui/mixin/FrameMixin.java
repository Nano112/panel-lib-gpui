package dev.harrison.panellibgpui.mixin;

import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
//? if >=26.3 {
/*import dev.harrison.panellibgpui.OffscreenOverlay;
import dev.harrison.panellibgpui.Overlay;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;
import com.mojang.renderpearl.api.textures.GpuTextureView;
*///?}

/**
 * 26.3 with a renderer other than OpenGL (Vulkan): draws the overlay onto the main render target right before
 * Minecraft blits it to the window. With OpenGL the overlay is drawn at present time instead (PresentMixin).
 * Earlier versions have no injection here.
 */
@Mixin(Minecraft.class)
public class FrameMixin {
    //? if >=26.3 {
    /*// Draws the overlay right before the blit, and hands Minecraft the docked composite instead of its own frame when
    // panels are docked. One handler, so drawing and choosing the texture cannot run in the wrong order.
    @ModifyArg(method = "renderFrame", at = @At(value = "INVOKE",
        target = "Lcom/mojang/renderpearl/api/device/GpuSurface;blitFromTexture(Lcom/mojang/renderpearl/api/commands/CommandEncoder;Lcom/mojang/renderpearl/api/textures/GpuTextureView;)V"),
        index = 1, require = 1)
    private GpuTextureView panellibGpui$composite(GpuTextureView frame) {
        if (!OffscreenOverlay.getActive()) return frame;
        OffscreenOverlay.beginFrame();
        Overlay.render();
        return OffscreenOverlay.swapchainView(frame);
    }
    *///?}
}
