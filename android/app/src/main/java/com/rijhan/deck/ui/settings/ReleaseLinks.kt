package com.rijhan.deck.ui.settings

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri

/** Opens a GitHub release page in the browser. Only https github.com links are opened. Never downloads. */
fun openReleasePage(context: Context, url: String) {
    if (!url.startsWith("https://github.com/")) return
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE))
    } catch (_: ActivityNotFoundException) {
        // No browser installed: nothing to open, and the user can try again later.
    }
}
