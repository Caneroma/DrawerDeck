package com.rijhan.deck.ui.settings

/** Version shown in About. A blank name (the package could not be read) shows a plain fallback. */
fun aboutVersionText(versionName: String): String = versionName.trim().ifEmpty { "Unavailable" }
