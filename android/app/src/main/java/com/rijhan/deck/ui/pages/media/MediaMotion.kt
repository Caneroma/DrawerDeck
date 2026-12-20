package com.rijhan.deck.ui.pages.media

import androidx.compose.runtime.Composable
import com.rijhan.deck.ui.theme.rememberDeckReduceMotion

/** True when the system turns animations off. Media transitions then snap to the end state. */
@Composable
fun rememberMediaReduceMotion(): Boolean = rememberDeckReduceMotion()
