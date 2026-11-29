package dev.harrison.panellibgpui.mixin;

import dev.harrison.panellibgpui.Compat;
import dev.harrison.panellibgpui.InputRouter;
import net.minecraft.client.KeyboardHandler;
//? if >=1.21.9 {
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
//?}
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Keyboard routing: Escape semantics, text input capture, otherwise pass-through. Keys, actions and modifiers are
 * converted to GLFW numbering (26.3 reports SDL scancodes) before they reach InputRouter. On 26.3 SDL text input also
 * arrives here: KeyboardHandler.textInput calls charTyped once per code point.
 */
@Mixin(KeyboardHandler.class)
public class KeyboardMixin {
    //? if >=1.21.9 {
    @Inject(method = "keyPress(JILnet/minecraft/client/input/KeyEvent;)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$key(long window, int action, KeyEvent event, CallbackInfo ci) {
        if (InputRouter.onKey(Compat.key(event.key()), Compat.action(action), Compat.mods(event.modifiers()))) ci.cancel();
    }

    @Inject(method = "charTyped(JLnet/minecraft/client/input/CharacterEvent;)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$char(long window, CharacterEvent event, CallbackInfo ci) {
        if (InputRouter.onChar(event.codepoint())) ci.cancel();
    }
    //?} else {
    /*@Inject(method = "keyPress(JIIII)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$key(long window, int key, int scancode, int action, int mods, CallbackInfo ci) {
        if (InputRouter.onKey(key, action, mods)) ci.cancel();
    }

    @Inject(method = "charTyped(JII)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$char(long window, int codepoint, int mods, CallbackInfo ci) {
        if (InputRouter.onChar(codepoint)) ci.cancel();
    }
    *///?}
}
