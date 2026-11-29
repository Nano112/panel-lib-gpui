package dev.harrison.panellibgpui.mixin;

import dev.harrison.panellibgpui.InputRouter;
import net.minecraft.client.KeyboardHandler;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Keyboard routing (1.21.9+ signatures): Escape semantics, text input capture, otherwise pass-through. */
@Mixin(KeyboardHandler.class)
public class KeyboardMixin {
    @Inject(method = "keyPress(JILnet/minecraft/client/input/KeyEvent;)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$key(long window, int action, KeyEvent event, CallbackInfo ci) {
        if (InputRouter.onKey(event.key(), action, event.modifiers())) ci.cancel();
    }

    @Inject(method = "charTyped(JLnet/minecraft/client/input/CharacterEvent;)V", at = @At("HEAD"), cancellable = true)
    private void panellibGpui$char(long window, CharacterEvent event, CallbackInfo ci) {
        if (InputRouter.onChar(event.codepoint())) ci.cancel();
    }
}
