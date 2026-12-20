package com.rijhan.deck.ui.components

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarVisuals
import com.rijhan.deck.core.control.Notice

/**
 * Snackbar text for a [Notice]. It has no duration of its own: the snackbar host ends it after
 * [com.rijhan.deck.core.control.NoticePolicy.lifetimeMs] for the notice's kind.
 */
class NoticeVisuals(val notice: Notice) : SnackbarVisuals {
    override val message: String get() = notice.message
    override val actionLabel: String? = null
    override val withDismissAction: Boolean = false
    override val duration: SnackbarDuration = SnackbarDuration.Indefinite
}
