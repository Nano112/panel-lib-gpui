package dev.harrison.panellibgpui.mixin;

import com.mojang.blaze3d.platform.Window;
import org.spongepowered.asm.mixin.Mixin;
//? if >=26.3 {
/*import dev.harrison.panellibgpui.OffscreenOverlay;
import org.lwjgl.sdl.SDLEvents;
import org.lwjgl.sdl.SDL_Event;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
*///?}

/**
 * 26.3: Minecraft's Window handles every SDL window event as its own. The hidden window that holds the overlay's
 * OpenGL context under Vulkan (OffscreenOverlay) would otherwise resize the game to 16x16. Earlier versions have no
 * injection here.
 */
@Mixin(Window.class)
public class WindowEventMixin {
    //? if >=26.3 {
    /*@Inject(method = "handleEvent", at = @At("HEAD"), cancellable = true, require = 1)
    private void panellibGpui$ignoreOverlayWindow(SDL_Event event, CallbackInfo ci) {
        if (OffscreenOverlay.isOwnWindow(SDLEvents.SDL_GetWindowFromEvent(event))) ci.cancel();
    }
    *///?}
}
