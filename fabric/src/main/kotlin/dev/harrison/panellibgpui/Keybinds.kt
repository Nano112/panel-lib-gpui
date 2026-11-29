package dev.harrison.panellibgpui

import com.mojang.blaze3d.platform.InputConstants
//? if >=26.1 {
/*import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper
*///?} else {
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper
//?}
import net.minecraft.client.KeyMapping
import net.minecraft.resources.Identifier

internal object Keybinds {
    //? if >=1.21.9 {
    private val CATEGORY: KeyMapping.Category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath("panellib_gpui", "main"))
    //?} else {
    /*private const val CATEGORY = "key.categories.panellib_gpui.main"
    *///?}
    lateinit var overlay: KeyMapping
        private set
    private val actions = ArrayList<Pair<KeyMapping, () -> Unit>>()

    // J by default: ImGui panel-lib (bundled by MC-Inspector) already owns K.
    fun registerBuiltins() { overlay = bind("key.panellib_gpui.overlay", Compat.KEY_J) }

    /** @param defaultKey GLFW key code (converted to SDL's numbering on 26.3+). */
    fun register(modId: String, name: String, defaultKey: Int, action: () -> Unit) {
        actions += bind("key.$modId.$name", defaultKey) to action
    }

    fun tick() {
        while (overlay.consumeClick()) Overlay.toggle()
        for ((km, action) in actions) while (km.consumeClick()) action()
    }

    private fun bind(key: String, defaultKey: Int): KeyMapping {
        val mapping = KeyMapping(key, InputConstants.Type.KEYSYM, Compat.nativeKey(defaultKey), CATEGORY)
        //? if >=26.1 {
        /*return KeyMappingHelper.registerKeyMapping(mapping)
        *///?} else {
        return KeyBindingHelper.registerKeyBinding(mapping)
        //?}
    }
}
