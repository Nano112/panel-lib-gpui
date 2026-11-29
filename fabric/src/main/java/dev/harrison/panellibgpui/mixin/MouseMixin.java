package dev.harrison.panellibgpui.mixin;

import dev.harrison.panellibgpui.InputRouter;
import dev.harrison.panellibgpui.Overlay;
import net.minecraft.client.MouseHandler;
import net.minecraft.client.input.MouseButtonInfo;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Mouse routing (1.21.9+ signatures). Same rules as panel-lib's ImGui overlay. */
@Mixin(MouseHandler.class)
public class MouseMixin {
    @Inject(method = "onButton(JLnet/minecraft/client/input/MouseButtonInfo;I)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$onButton(long window, MouseButtonInfo info, int action, CallbackInfo ci) {
        if (InputRouter.onButton(info.button(), action, info.modifiers())) ci.cancel();
    }

    @Inject(method = "onMove(JDD)V", at = @At("HEAD"))
    private void panellibGpui$onMove(long window, double x, double y, CallbackInfo ci) {
        InputRouter.onMove(x, y);
    }

    @Inject(method = "onScroll(JDD)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$onScroll(long window, double dx, double dy, CallbackInfo ci) {
        if (InputRouter.onScroll(dx, dy)) ci.cancel();
    }

    @Inject(method = "handleAccumulatedMovement()V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$look(CallbackInfo ci) {
        if (Overlay.isFocused()) ci.cancel();
    }

    @Inject(method = "grabMouse()V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$grab(CallbackInfo ci) {
        if (Overlay.isFocused()) ci.cancel();
    }
}
