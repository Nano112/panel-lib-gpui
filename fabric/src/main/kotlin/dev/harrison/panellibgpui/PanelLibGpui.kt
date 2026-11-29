package dev.harrison.panellibgpui

import dev.harrison.panellibgpui.api.PanelLibGpuiApi
import dev.harrison.panellibgpui.api.PanelLibGpuiEntrypoint
import dev.harrison.panellibgpui.bridge.Native
import net.fabricmc.api.ClientModInitializer
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents
import net.fabricmc.loader.api.FabricLoader
import org.slf4j.LoggerFactory

object PanelLibGpui : ClientModInitializer {
    val LOG = LoggerFactory.getLogger("panel-lib-gpui")!!
    /** Recent native events (newest last), for diagnostics and agent-driven verification. */
    val events = ArrayDeque<String>()

    @JvmStatic fun api(): PanelLibGpuiApi = Registry

    override fun onInitializeClient() {
        Native.load()
        if (Native.isLoaded()) LOG.info("panel_host native library loaded") else LOG.error("panel_host failed to load: {}", Native.loadError())
        Keybinds.registerBuiltins()
        for (c in FabricLoader.getInstance().getEntrypointContainers("panellib_gpui", PanelLibGpuiEntrypoint::class.java)) {
            try { c.entrypoint.init(Registry) } catch (t: Throwable) { LOG.error("{} failed to initialise", c.provider.metadata.id, t) }
        }
        ClientTickEvents.END_CLIENT_TICK.register { Keybinds.tick() }
        ClientLifecycleEvents.CLIENT_STOPPING.register { if (Native.isLoaded()) runCatching { Native.shutdown() } }
    }

    /** One-line JSON snapshot of overlay + native state (exec_script friendly). */
    @JvmStatic fun debugState(): String {
        val native = if (Native.isLoaded()) Native.debug() ?: "null" else Json.write("not loaded: " + Native.loadError())
        val panels = Registry.panels.values.joinToString(",") { Json.write(it.id) + ":" + it.isOpen }
        val ev = events.joinToString(",") { Json.write(it) }
        return "{\"open\":" + Overlay.isOpen() + ",\"visible\":" + Overlay.isVisible() + ",\"focused\":" + Overlay.isFocused() +
            ",\"gameFocus\":" + Overlay.gameFocus + ",\"modal\":" + (Registry.modal != null) + ",\"cursorKind\":" + Overlay.cursorKind() +
            ",\"reloads\":" + DevReload.reloads + ",\"viewport\":" + Viewport.debug() + ",\"panels\":{" + panels + "},\"events\":[" + ev + "],\"native\":" + native + "}"
    }
}
