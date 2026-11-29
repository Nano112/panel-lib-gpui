package dev.harrison.panellibgpui.demo

/** The demo menus only load with -Dpanellib.gpui.demos=true (set by this project's runClient), not in mods that bundle the library. */
internal fun demosEnabled(): Boolean = System.getProperty("panellib.gpui.demos").toBoolean()
