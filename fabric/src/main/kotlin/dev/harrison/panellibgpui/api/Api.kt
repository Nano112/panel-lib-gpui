package dev.harrison.panellibgpui.api

/**
 * Public API, shaped like panel-lib's PanelLibApi so mods port with minimal changes. Mods contribute
 * through the "panellib_gpui" entrypoint. Panel content is declared each frame with the [Ui] builder
 * (immediate-mode style); state lives in the mod, events call back into it.
 */
fun interface PanelLibGpuiEntrypoint {
    fun init(api: PanelLibGpuiApi)
}

interface PanelLibGpuiApi {
    fun registerMod(id: String, name: String): ModHandle
    fun openOverlay()
    fun closeOverlay()
    fun toggleOverlay()
    fun isOverlayOpen(): Boolean
    fun isOverlayFocused(): Boolean
    fun anyPanelOpen(): Boolean
    fun panel(fullId: String): PanelHandle?
    fun closeTopPanel(): Boolean
    fun confirm(title: String, message: String, confirmLabel: String = "Confirm", danger: Boolean = false, onConfirm: () -> Unit)
    fun setAccent(hex: String)
    fun accent(): String
    fun setStatus(text: String?)
}

interface ModHandle {
    val id: String
    val name: String
    fun panel(id: String, title: String, width: Float = 320f, height: Float = 420f, content: Ui.() -> Unit): PanelHandle
    fun menuItem(label: String, visible: () -> Boolean = { true }, enabled: () -> Boolean = { true }, action: () -> Unit)
    fun menuSeparator()
    fun frameHook(keepsOverlayOpen: () -> Boolean = { false }, hook: () -> Unit)
    fun keybind(name: String, defaultKey: Int, action: () -> Unit)
}

interface PanelHandle {
    /** "modId:panelId" */
    val id: String
    val title: String
    val isOpen: Boolean
    fun open()
    fun close()
    fun toggle()
    fun onClose(callback: () -> Unit): PanelHandle
}

/** A widget event from the native side. */
data class UiEvent(val kind: String, val id: String, val value: Any?)

/** Declarative panel content. Widget ids are scoped to the panel ("modId:panel/widgetId"). */
class Ui internal constructor(
    private val panelId: String,
    internal val nodes: MutableList<Map<String, Any?>>,
    private val handlers: MutableMap<String, (UiEvent) -> Unit>,
) {
    private fun full(id: String) = "$panelId/$id"

    fun text(s: String, dim: Boolean = false) { nodes += mapOf("t" to "text", "s" to s, "dim" to dim) }
    fun heading(s: String) { nodes += mapOf("t" to "heading", "s" to s) }
    fun separator() { nodes += mapOf("t" to "separator") }
    fun progress(value: Float) { nodes += mapOf("t" to "progress", "value" to value) }
    fun tag(s: String, kind: String? = null) { nodes += mapOf("t" to "tag", "s" to s, "kind" to kind) }
    fun keyValue(k: String, v: String) { nodes += mapOf("t" to "key_value", "k" to k, "v" to v) }

    fun button(id: String, label: String, variant: String? = null, onClick: () -> Unit) {
        nodes += mapOf("t" to "button", "id" to id, "label" to label, "variant" to variant)
        handlers[full(id)] = { if (it.kind == "click") onClick() }
    }

    fun checkbox(id: String, label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
        nodes += mapOf("t" to "checkbox", "id" to id, "label" to label, "checked" to checked)
        handlers[full(id)] = { if (it.kind == "toggle") onChange(it.value as? Boolean ?: !checked) }
    }

    fun textField(id: String, value: String, placeholder: String = "", onSubmit: ((String) -> Unit)? = null, onChange: (String) -> Unit) {
        nodes += mapOf("t" to "input", "id" to id, "value" to value, "placeholder" to placeholder)
        handlers[full(id)] = {
            val v = it.value as? String ?: ""
            when (it.kind) {
                "change" -> onChange(v)
                "submit" -> onSubmit?.invoke(v)
            }
        }
    }

    fun row(content: Ui.() -> Unit) {
        val child = Ui(panelId, ArrayList(), handlers)
        child.content()
        nodes += mapOf("t" to "row", "children" to child.nodes)
    }
}
