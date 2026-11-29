package dev.harrison.panellibgpui

/** Minimal JSON writer for the UI tree (String, Number, Boolean, null, List, Map). */
internal object Json {
    fun write(v: Any?): String = StringBuilder(4096).also { write(it, v) }.toString()

    private fun write(sb: StringBuilder, v: Any?) {
        when (v) {
            null -> sb.append("null")
            is String -> str(sb, v)
            is Boolean -> sb.append(if (v) "true" else "false")
            is Float -> sb.append(if (v.isFinite()) v.toString() else "0")
            is Double -> sb.append(if (v.isFinite()) v.toString() else "0")
            is Number -> sb.append(v.toString())
            is Map<*, *> -> {
                sb.append('{')
                var first = true
                for ((k, value) in v) {
                    if (value == null) continue
                    if (!first) sb.append(',')
                    first = false
                    str(sb, k.toString()); sb.append(':'); write(sb, value)
                }
                sb.append('}')
            }
            is FloatArray -> arr(sb, v.size) { i -> sb.append(if (v[i].isFinite()) v[i].toString() else "0") }
            is DoubleArray -> arr(sb, v.size) { i -> sb.append(if (v[i].isFinite()) v[i].toString() else "0") }
            is IntArray -> arr(sb, v.size) { i -> sb.append(v[i]) }
            is Array<*> -> write(sb, v.asList())
            is Iterable<*> -> {
                sb.append('[')
                var first = true
                for (item in v) { if (!first) sb.append(','); first = false; write(sb, item) }
                sb.append(']')
            }
            else -> str(sb, v.toString())
        }
    }

    private inline fun arr(sb: StringBuilder, n: Int, item: (Int) -> Unit) {
        sb.append('[')
        for (i in 0 until n) { if (i > 0) sb.append(','); item(i) }
        sb.append(']')
    }

    private fun str(sb: StringBuilder, s: String) {
        sb.append('"')
        for (c in s) {
            when (c) {
                '"' -> sb.append("\\\"")
                '\\' -> sb.append("\\\\")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                else -> if (c < ' ') sb.append(String.format("\\u%04x", c.code)) else sb.append(c)
            }
        }
        sb.append('"')
    }
}
