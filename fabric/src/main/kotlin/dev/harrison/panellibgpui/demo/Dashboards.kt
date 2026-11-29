package dev.harrison.panellibgpui.demo

import dev.harrison.panellibgpui.Compat
import dev.harrison.panellibgpui.Registry
import dev.harrison.panellibgpui.api.*
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents
import net.minecraft.client.Minecraft
import net.minecraft.client.multiplayer.ClientLevel
import net.minecraft.core.BlockPos
import net.minecraft.core.registries.BuiltInRegistries
import net.minecraft.world.entity.Entity
import net.minecraft.world.entity.LivingEntity
import net.minecraft.world.entity.monster.Enemy
import net.minecraft.world.entity.player.Player
import net.minecraft.world.level.GameType
import net.minecraft.world.level.LightLayer
import net.minecraft.world.level.levelgen.Heightmap
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import kotlin.math.*

/** Fixed-size history of samples for charts. */
class Ring(private val n: Int) {
    private val a = FloatArray(n)
    private var i = 0
    var size = 0
        private set
    fun add(v: Float) { a[i] = v; i = (i + 1) % n; if (size < n) size++ }
    fun last() = if (size == 0) 0f else a[(i - 1 + n) % n]
    fun toArray(k: Int = size): FloatArray { val m = min(k, size); return FloatArray(m) { a[(i - m + it + n) % n] } }
    fun avg(k: Int = size): Float { val v = toArray(k); return if (v.isEmpty()) 0f else v.average().toFloat() }
}

private const val RED = "#f85149"; private const val GREEN = "#3fb950"; private const val AMBER = "#f5a524"
private const val PURPLE = "#a371f7"; private const val CYAN = "#39c5cf"; private const val BLUE = "#5b8def"; private const val GRAY = "#8b8f98"

/** Dashboard state, readable from exec_script (DashState.INSTANCE). */
object DashState {
    // perf
    val frameMs = Ring(240); val fps = Ring(120); val mspt = Ring(120); val heap = Ring(120)
    var lastFrameNs = 0L
    // player
    val speed = Ring(200); val altitude = Ring(200)
    var lastX = Double.NaN; var lastZ = Double.NaN
    // minimap
    @JvmField var mapRadius = 32
    var mapCells = IntArray(0); var mapN = 0; var mapMarkers = emptyList<Marker>()
    // entities
    @JvmField var radius = 48f
    var nearby = emptyList<Entity>()
    var selectedEntity: Int? = null
    // world
    var pendingTime: Int? = null
    // console
    val log = ArrayDeque<LogLine>()
    @JvmField var cmd = ""
    // gallery
    @JvmField var clicks = 0
    var fullbright = true; var hitboxes = false; var fov = 90f; var weather = 0; var mode: Int? = 1; var swatch = 0
    var tableSel: Int? = null; var treeSel = "nether"; var name = ""
    var ticks = 0L

    fun say(s: String, kind: String? = null) {
        log.addLast(LogLine("[" + LocalTime.now().format(DateTimeFormatter.ofPattern("HH:mm:ss")) + "] " + s, kind))
        while (log.size > 300) log.removeFirst()
    }
}

/** Live dashboards built on the panel-lib GPUI API: charts that update, docking presets, world controls. */
class Dashboards : PanelLibGpuiEntrypoint {
    private val s = DashState
    private val mc get() = Minecraft.getInstance()

    override fun init(api: PanelLibGpuiApi) {
        if (!demosEnabled()) return
        val mod = api.registerMod("dash", "Dashboards")
        mod.panel("perf", "Performance", 360f, 520f, Dock.RIGHT) { perf() }
        mod.panel("player", "Player", 320f, 480f, Dock.LEFT) { player() }
        mod.panel("map", "Minimap", 300f, 420f, Dock.LEFT) { minimap() }
        mod.panel("entities", "Entities", 360f, 520f, Dock.RIGHT) { entities() }
        mod.panel("world", "World", 340f, 480f, Dock.RIGHT) { world() }
        mod.panel("console", "Console", 520f, 320f, Dock.BOTTOM) { console() }
        mod.panel("gallery", "Widget gallery", 380f, 520f) { gallery(api) }

        val dashboard = Layout(
            left = listOf(listOf("dash:player"), listOf("dash:map")),
            right = listOf(listOf("dash:perf"), listOf("dash:entities", "dash:world")),
            bottom = listOf(listOf("dash:console")),
            sizes = mapOf("left" to 300f, "right" to 360f, "bottom" to 200f),
        )
        mod.menuSeparator()
        mod.menuItem("Dashboard layout") { api.applyLayout(dashboard) }
        mod.menuItem("Everything floating") { Registry.openPanels().forEach { api.panel(it)?.dock(Dock.FLOAT) } }
        mod.menuItem("Everything docked right") { api.applyLayout(Layout(right = listOf(Registry.openPanels()))) }
        mod.menuItem("Close all panels") { api.closeAllPanels() }

        mod.frameHook {
            val now = System.nanoTime()
            if (s.lastFrameNs != 0L) s.frameMs.add(((now - s.lastFrameNs) / 1e6).toFloat().coerceAtMost(250f))
            s.lastFrameNs = now
        }
        ClientTickEvents.END_CLIENT_TICK.register { tick() }
        ClientReceiveMessageEvents.GAME.register { msg, overlay -> if (!overlay) s.say(msg.string, "dim") }
        ClientReceiveMessageEvents.CHAT.register { msg, _, _, _, _ -> s.say(msg.string) }
    }

    // ---------------------------------------------------------------- sampling
    private fun tick() {
        val p = mc.player ?: return
        val lv = mc.level ?: return
        s.ticks++
        if (!s.lastX.isNaN()) s.speed.add((hypot(p.x - s.lastX, p.z - s.lastZ) * 20).toFloat())
        s.lastX = p.x; s.lastZ = p.z
        s.altitude.add(p.y.toFloat())
        if (s.ticks % 10 == 0L) {
            s.fps.add(mc.fps.toFloat())
            mc.singleplayerServer?.let { s.mspt.add(it.currentSmoothedTickTime) }
            val rt = Runtime.getRuntime()
            s.heap.add(((rt.totalMemory() - rt.freeMemory()) / 1048576).toFloat())
            updateMap(p, lv)
        }
        if (s.ticks % 5 == 0L) {
            val r2 = (s.radius * s.radius).toDouble()
            s.nearby = lv.entitiesForRendering().filter { it !== p && it.distanceToSqr(p) <= r2 }.sortedBy { it.distanceToSqr(p) }
        }
        s.pendingTime?.let { t -> if (s.ticks % 3 == 0L) { p.connection.sendCommand("time set " + t); s.pendingTime = null } }
    }

    private fun updateMap(p: Player, lv: ClientLevel) {
        val r = s.mapRadius; val n = 2 * r + 1
        val cx = p.blockX; val cz = p.blockZ
        val cells = IntArray(n * n); val hs = IntArray(n * n)
        val m = BlockPos.MutableBlockPos()
        for (dz in 0 until n) for (dx in 0 until n) {
            val x = cx - r + dx; val z = cz - r + dz; val k = dz * n + dx
            if (!lv.hasChunk(x shr 4, z shr 4)) { cells[k] = 0x0d1117; hs[k] = Int.MIN_VALUE; continue }
            var y = lv.getHeight(Heightmap.Types.WORLD_SURFACE, x, z) - 1
            var col = 0
            while (y > lv.minY) {
                m.set(x, y, z)
                col = lv.getBlockState(m).getMapColor(lv, m).col
                if (col != 0) break
                y--
            }
            cells[k] = col; hs[k] = y
        }
        // Vanilla-style relief: brighter when higher than the block to the north, darker when lower.
        for (dz in 1 until n) for (dx in 0 until n) {
            val k = dz * n + dx; val h = hs[k]; val hn = hs[k - n]
            if (h == Int.MIN_VALUE || hn == Int.MIN_VALUE) continue
            val f = when { h > hn -> 1.0f; h == hn -> 0.86f; else -> 0.71f }
            val c = cells[k]
            cells[k] = (((c shr 16 and 255) * f).toInt() shl 16) or (((c shr 8 and 255) * f).toInt() shl 8) or ((c and 255) * f).toInt()
        }
        val markers = ArrayList<Marker>()
        for (e in lv.entitiesForRendering()) {
            if (e === p || markers.size > 80) continue
            val mx = (e.x - (cx - r)).toFloat(); val my = (e.z - (cz - r)).toFloat()
            if (mx < 0 || my < 0 || mx > n || my > n) continue
            markers += Marker(mx, my, kindColor(e))
        }
        markers += Marker((p.x - (cx - r)).toFloat(), (p.z - (cz - r)).toFloat(), "#ffffff", (p.yRot + 180f).mod(360f))
        s.mapCells = cells; s.mapN = n; s.mapMarkers = markers
    }

    private fun kindColor(e: Entity) = when (e) {
        is Player -> BLUE
        is Enemy -> RED
        is LivingEntity -> GREEN
        else -> GRAY
    }

    private fun kindName(e: Entity) = when (e) {
        is Player -> "Players"
        is Enemy -> "Hostile"
        is LivingEntity -> "Passive"
        else -> "Other"
    }

    private fun typeName(e: Entity) = BuiltInRegistries.ENTITY_TYPE.getKey(e.type).path.replace('_', ' ')
    private fun f1(v: Float) = "%.1f".format(v)

    // ---------------------------------------------------------------- panels
    private fun Ui.perf() {
        val fpsNow = mc.fps
        val avgFps = s.fps.avg()
        val frameAvg = s.frameMs.avg(30)
        val mspt = s.mspt.last()
        val rt = Runtime.getRuntime()
        val usedMb = s.heap.last(); val maxMb = (rt.maxMemory() / 1048576).toFloat()
        grid(2) {
            stat("FPS", fpsNow.toString(), delta = if (s.fps.size > 4) "%+.0f".format(fpsNow - avgFps) else null, good = fpsNow >= avgFps, trend = s.fps.toArray(60))
            stat("Frame", f1(frameAvg) + " ms", trend = s.frameMs.toArray(90), color = AMBER)
            stat("MSPT", if (mc.singleplayerServer != null) f1(mspt) else "remote", good = mspt < 50f,
                delta = if (mspt < 50f) "ok" else "lagging", trend = s.mspt.toArray(60), color = GREEN)
            stat("Heap", "%.0f MB".format(usedMb), delta = "of %.0f".format(maxMb), trend = s.heap.toArray(60), color = PURPLE)
        }
        val frames = s.frameMs.toArray()
        lineChart(listOf(Series("frame time", frames, AMBER, fill = true), Series("60 fps", FloatArray(frames.size) { 16.7f }, GRAY)),
            height = 120f, min = 0f, unit = " ms")
        row(justify = "between") {
            gauge(usedMb / maxMb, label = "heap", text = "%.0f%%".format(100 * usedMb / maxMb), color = PURPLE, size = 96f)
            gauge(mspt, max = 50f, label = "mspt", text = f1(mspt), color = if (mspt < 40) GREEN else RED, size = 96f)
            val tps = if (mspt <= 50f) 20f else 1000f / mspt
            gauge(tps, max = 20f, label = "tps", text = f1(tps), color = CYAN, size = 96f)
        }
        val lv = mc.level
        keyValue("Chunks loaded", lv?.chunkSource?.loadedChunksCount?.toString() ?: "-")
        keyValue("Entities", lv?.entitiesForRendering()?.count()?.toString() ?: "-")
        keyValue("Render distance", mc.options.renderDistance().get().toString() + " chunks")
    }

    private fun Ui.player() {
        val p = mc.player ?: return text("Not in a world", dim = true)
        val lv = mc.level!!
        heading(p.name.string)
        row {
            tag(mc.gameMode?.playerMode?.getName() ?: "?")
            tag(Compat.keyPath(lv.dimension()), "success")
            if (p.onGround()) tag("on ground") else tag("airborne", "warning")
        }
        progress(p.health / p.maxHealth, "Health  " + f1(p.health) + " / " + f1(p.maxHealth), RED)
        progress(p.foodData.foodLevel / 20f, "Food  " + p.foodData.foodLevel + " / 20", AMBER)
        if (p.airSupply < p.maxAirSupply) progress(max(0, p.airSupply) / p.maxAirSupply.toFloat(), "Air", CYAN)
        progress(p.experienceProgress, "XP level " + p.experienceLevel, GREEN)
        val yaw = (p.yRot + 180f).mod(360f)
        val dirs = arrayOf("N", "NE", "E", "SE", "S", "SW", "W", "NW")
        columns {
            column(gap = 2f) {
                text("SPEED", dim = true, size = 10f)
                text(f1(s.speed.avg(10)) + " b/s", size = 18f, color = CYAN)
                sparkline(s.speed.toArray(), CYAN, 36f)
            }
            column(gap = 2f) {
                text("ALTITUDE", dim = true, size = 10f)
                text("y " + p.blockY, size = 18f, color = PURPLE)
                sparkline(s.altitude.toArray(), PURPLE, 36f)
            }
        }
        gauge(yaw / 360f, label = "facing", text = dirs[((yaw + 22.5f) / 45f).toInt() % 8] + " " + yaw.roundToInt() + "°", color = BLUE, size = 100f)
        val pos = p.blockPosition()
        keyValue("Position", "%.1f  %.1f  %.1f".format(p.x, p.y, p.z))
        keyValue("Biome", lv.getBiome(pos).unwrapKey().map { Compat.keyPath(it).replace('_', ' ') }.orElse("?"), GREEN)
        keyValue("Light", "block " + lv.getBrightness(LightLayer.BLOCK, pos) + " · sky " + lv.getBrightness(LightLayer.SKY, pos))
    }

    private fun Ui.minimap() {
        if (s.mapN == 0) return text("Waiting for the world…", dim = true)
        val cell = (264f / s.mapN).coerceIn(2f, 9f)
        heatmap(s.mapN, s.mapN, s.mapCells, cell, s.mapMarkers)
        row(gap = 10f) {
            badge("you", "#ffffff"); badge("hostile", RED); badge("passive", GREEN); badge("player", BLUE)
        }
        slider("zoom", "Radius", s.mapRadius.toFloat(), 8f, 64f, 4f, decimals = 0, suffix = " blocks") { s.mapRadius = it.roundToInt() }
        mc.player?.let { keyValue("Centre", it.blockX.toString() + ", " + it.blockZ) }
    }

    private fun Ui.entities() {
        val p = mc.player ?: return text("Not in a world", dim = true)
        slider("radius", "Radius", s.radius, 8f, 128f, 8f, decimals = 0, suffix = " blocks") { s.radius = it }
        val list = s.nearby.filter { it.isAlive }
        val byType = list.groupingBy(::typeName).eachCount().entries.sortedByDescending { it.value }.take(6)
        if (byType.isEmpty()) text("Nothing nearby.", dim = true)
        else barChart(byType.map { Bar(it.key, it.value.toFloat()) }, height = 120f)
        val kinds = list.groupingBy(::kindName).eachCount()
        val kindColors = mapOf("Hostile" to RED, "Passive" to GREEN, "Players" to BLUE, "Other" to GRAY)
        donut(kinds.entries.sortedByDescending { it.value }.map { Bar(it.key, it.value.toFloat(), kindColors[it.key]) }, 92f, list.size.toString())
        val shown = list.take(40)
        val rows = shown.map { e -> listOf(typeName(e), f1(e.distanceTo(p)), (e as? LivingEntity)?.let { f1(it.health) } ?: "-") }
        val sel = shown.indexOfFirst { it.id == s.selectedEntity }.takeIf { it >= 0 }
        table("near", listOf(Column("Type", weight = 2f), Column("Dist", "right"), Column("HP", "right")), rows, sel, 180f) {
            s.selectedEntity = shown.getOrNull(it)?.id
        }
        val e = shown.getOrNull(sel ?: -1)
        if (e != null) card(typeName(e)) {
            keyValue("Position", "%.1f  %.1f  %.1f".format(e.x, e.y, e.z))
            keyValue("Kind", kindName(e), kindColor(e))
            row {
                button("tp", "Teleport to", "primary") { p.connection.sendCommand("tp @s %.2f %.2f %.2f".format(e.x, e.y, e.z)) }
                button("clear", "Deselect", "ghost") { s.selectedEntity = null }
            }
        }
    }

    private fun Ui.world() {
        val p = mc.player ?: return text("Not in a world", dim = true)
        val lv = mc.level!!
        val t = s.pendingTime ?: Compat.timeOfDay(lv)
        val hours = (t / 1000 + 6) % 24; val minutes = (t % 1000) * 60 / 1000
        card("Time") {
            row(justify = "between") {
                text("%02d:%02d".format(hours, minutes), size = 22f)
                if (t in 0..12000) tag("day", "warning") else tag("night")
            }
            slider("time", null, t.toFloat(), 0f, 23900f, 100f, decimals = 0, suffix = " ticks") { s.pendingTime = it.roundToInt() }
            row {
                for ((label, v) in listOf("Sunrise" to 23000, "Noon" to 6000, "Sunset" to 12000, "Midnight" to 18000))
                    button("t" + v, label, "ghost") { p.connection.sendCommand("time set " + v) }
            }
        }
        card("Weather") {
            val w = if (lv.isThundering) 2 else if (lv.isRaining) 1 else 0
            radio("weather", listOf("Clear", "Rain", "Thunder"), w, horizontal = true) {
                p.connection.sendCommand("weather " + listOf("clear", "rain", "thunder")[it])
            }
        }
        card("Game mode") {
            val modes = GameType.entries
            select("mode", modes.map { it.getName().replaceFirstChar(Char::uppercase) }, mc.gameMode?.playerMode?.ordinal) {
                p.connection.sendCommand("gamemode " + modes[it].getName())
            }
        }
        card("Client") {
            val o = mc.options
            slider("fov", "Field of view", o.fov().get().toFloat(), 30f, 110f, 1f, decimals = 0, suffix = "°") { o.fov().set(it.roundToInt()) }
            slider("rd", "Render distance", o.renderDistance().get().toFloat(), 2f, 32f, 1f, decimals = 0, suffix = " chunks") { o.renderDistance().set(it.roundToInt()) }
            slider("gamma", "Brightness", (o.gamma().get() * 100).toFloat(), 0f, 100f, 1f, decimals = 0, suffix = "%") { o.gamma().set(it / 100.0) }
            switch("bob", "View bobbing", o.bobView().get()) { o.bobView().set(it) }
            switch("shadows", "Entity shadows", o.entityShadows().get()) { o.entityShadows().set(it) }
            switch("hud", "Hide vanilla HUD", Compat.hudHidden) { Compat.hudHidden = it }
        }
    }

    private fun Ui.console() {
        log("log", s.log.toList(), 110f)
        columns {
            textField("cmd", s.cmd, "Chat, or /command… (Enter sends)", onSubmit = ::send) { s.cmd = it }
            row(justify = "end") {
                text(s.log.size.toString() + " lines", dim = true, size = 11f)
                button("send", "Send", "primary") { send(s.cmd) }
                button("clear", "Clear", "ghost") { s.log.clear() }
            }
        }
    }

    private fun send(text: String) {
        val p = mc.player ?: return
        val t = text.trim()
        if (t.isEmpty()) return
        s.say("> " + t, "accent")
        if (t.startsWith("/")) p.connection.sendCommand(t.substring(1)) else p.connection.sendChat(t)
        s.cmd = ""
    }

    private var orbit = 0f; private var tilt = 0f; private var zoom = 1f
    private fun Ui.gallery(api: PanelLibGpuiApi) {
        tabs("tabs") {
            tab("Images") {
                // Minecraft's main colour target (bottom-up framebuffer texture): a live thumbnail of the game.
                val tex = (Compat.mainTarget().colorTexture as? com.mojang.blaze3d.opengl.GlTexture)?.glId() ?: 0
                text("${Icons.EYE}  Live game view: a GL texture from the same context, flipped", dim = true)
                image(tex, aspect = 16f / 9f, flip = true, radius = 6f, opaque = true)
                row {
                    image(0, 120f, 68f, placeholder = "${Icons.CUBE}  loading")
                    interactiveImage("orbit", tex, 120f, 68f, flip = true, opaque = true, onWheel = { zoom = (zoom * if (it > 0) 1.1f else 0.9f) }) { dx, dy, b ->
                        if (b == 0) { orbit += dx; tilt += dy }
                    }
                }
                text("drag the right image: orbit %.0f, tilt %.0f, zoom %.2f".format(orbit, tilt, zoom), mono = true)
            }
            tab("Inputs") {
                row {
                    button("primary", "Primary", "primary") { s.clicks++ }
                    button("default", "Default") { s.clicks++ }
                    button("danger", "Danger", "danger") { s.clicks++ }
                    button("ghost", "Ghost", "ghost") { s.clicks++ }
                }
                keyValue("Clicks", s.clicks.toString())
                switch("fullbright", "Fullbright", s.fullbright) { s.fullbright = it }
                checkbox("hitboxes", "Show hitboxes", s.hitboxes) { s.hitboxes = it }
                slider("fov", "FOV", s.fov, 30f, 110f, 1f, decimals = 0) { s.fov = it }
                radio("weather", listOf("Clear", "Rain", "Thunder"), s.weather, horizontal = true) { s.weather = it }
                select("mode", listOf("Survival", "Creative", "Adventure", "Spectator"), s.mode) { s.mode = it }
                textField("name", s.name, "Type here…") { s.name = it }
                text("Accent", dim = true)
                val accents = listOf(BLUE, "#ff5da2", GREEN, AMBER, PURPLE)
                swatches("accent", accents, s.swatch) { s.swatch = it; api.setAccent(accents[it]) }
            }
            tab("Charts") {
                val t = s.ticks / 4f
                val a = FloatArray(80) { sin((it + t) / 7f) * 30 + 50 + sin((it + t) / 2.3f) * 8 }
                val b = FloatArray(80) { cos((it + t) / 9f) * 20 + 30 }
                lineChart(listOf(Series("alpha", a, fill = true), Series("beta", b, AMBER)), height = 110f)
                barChart(listOf(Bar("mon", 12f), Bar("tue", 19f), Bar("wed", 7f), Bar("thu", 15f + 5 * sin(t / 5)), Bar("fri", 22f)), height = 100f)
                barChart(listOf(Bar("iron", 64f, "#c9d1d9"), Bar("gold", 23f, AMBER), Bar("diamond", 9f, CYAN)), height = 80f, horizontal = true)
                row(justify = "between") {
                    gauge(0.5f + 0.45f * sin(t / 10), label = "load", size = 90f)
                    donut(listOf(Bar("a", 3f), Bar("b", 2f), Bar("c", 1f)), 90f, "6", legend = false)
                    column { sparkline(a, height = 30f); sparkline(b, AMBER, 30f) }
                }
            }
            tab("Data") {
                table("table", listOf(Column("Item", weight = 2f), Column("Count", "right"), Column("Value", "right")),
                    listOf(listOf("Oak log", "64", "12.0"), listOf("Diamond", "3", "450.0"), listOf("Redstone", "128", "2.5"), listOf("Emerald", "17", "90.0")),
                    s.tableSel, onSelect = { s.tableSel = it })
                tree("tree", listOf(
                    TreeItem("world", "World", listOf(TreeItem("overworld", "Overworld"), TreeItem("nether", "Nether"), TreeItem("end", "The End")), "3"),
                    TreeItem("server", "Server", listOf(TreeItem("players", "Players", listOf(TreeItem("you", "You")))))), s.treeSel) { s.treeSel = it }
                collapsible("more", "Collapsible section") {
                    text("monospace text", mono = true)
                    row { tag("tag"); tag("ok", "success"); tag("warn", "warning"); tag("bad", "danger"); badge("badge", PURPLE) }
                }
            }
        }
    }
}
