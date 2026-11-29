package dev.harrison.panellibgpui.mixin;

import dev.harrison.panellibgpui.Compat;
import dev.harrison.panellibgpui.InputRouter;
import dev.harrison.panellibgpui.Overlay;
import net.minecraft.client.MouseHandler;
//? if >=1.21.9 {
import net.minecraft.client.input.MouseButtonInfo;
//?}
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Mouse routing. Same rules as panel-lib's ImGui overlay; buttons and actions in GLFW numbering. */
@Mixin(MouseHandler.class)
public class MouseMixin {
    //? if >=1.21.9 {
    @Inject(method = "onButton(JLnet/minecraft/client/input/MouseButtonInfo;I)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$onButton(long window, MouseButtonInfo info, int action, CallbackInfo ci) {
        if (InputRouter.onButton(Compat.button(info.button()), Compat.action(action), Compat.mods(info.modifiers()))) ci.cancel();
    }
    //?} else {
    /*@Inject(method = "onPress(JIII)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$onButton(long window, int button, int action, int mods, CallbackInfo ci) {
        if (InputRouter.onButton(button, action, mods)) ci.cancel();
    }
    *///?}

    //? if >=26.3 {
    /*@Inject(method = "onMove(JDDDD)V", at = @At("HEAD"))
    private void panellibGpui$onMove(long window, double x, double y, double dx, double dy, CallbackInfo ci) {
        InputRouter.onMove(x, y);
    }
    *///?} else {
    @Inject(method = "onMove(JDD)V", at = @At("HEAD"))
    private void panellibGpui$onMove(long window, double x, double y, CallbackInfo ci) {
        InputRouter.onMove(x, y);
    }
    //?}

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
