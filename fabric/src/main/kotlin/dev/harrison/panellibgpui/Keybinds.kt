package dev.harrison.panellibgpui

import com.mojang.blaze3d.platform.InputConstants
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper
import net.minecraft.client.KeyMapping
import net.minecraft.resources.Identifier
import org.lwjgl.glfw.GLFW

internal object Keybinds {
    private val CATEGORY: KeyMapping.Category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath("panellib_gpui", "main"))
    lateinit var overlay: KeyMapping
        private set
    private val actions = ArrayList<Pair<KeyMapping, () -> Unit>>()

    // J by default: ImGui panel-lib (bundled by MC-Inspector) already owns K.
    fun registerBuiltins() { overlay = bind("key.panellib_gpui.overlay", GLFW.GLFW_KEY_J) }

    fun register(modId: String, name: String, defaultKey: Int, action: () -> Unit) {
        actions += bind("key.$modId.$name", defaultKey) to action
    }

    fun tick() {
        while (overlay.consumeClick()) Overlay.toggle()
        for ((km, action) in actions) while (km.consumeClick()) action()
    }

    private fun bind(key: String, defaultKey: Int): KeyMapping =
        KeyBindingHelper.registerKeyBinding(KeyMapping(key, InputConstants.Type.KEYSYM, defaultKey, CATEGORY))
}
