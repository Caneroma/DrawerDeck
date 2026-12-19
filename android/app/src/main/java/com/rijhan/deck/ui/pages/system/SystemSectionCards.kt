package com.rijhan.deck.ui.pages.system

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning

internal fun temperatureColor(level: TempLevel): Color = when (level) {
    TempLevel.NORMAL -> DeckText
    TempLevel.WARM -> DeckWarning
    TempLevel.HOT -> DeckDanger
}

/** One hardware card: a micro label title with the temperature summary on the right, then the body. */
@Composable
internal fun SectionCard(
    title: String,
    temperature: SectionTemperature?,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    DeckCard(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(DeckSpacing.lg),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            DeckMicroLabel(
                text = title,
                modifier = Modifier.weight(1f),
            )
            if (temperature != null) {
                Text(
                    text = temperature.value,
                    style = DeckMonoSmall,
                    color = temperatureColor(temperature.level),
                    maxLines = 1,
                    softWrap = false,
                )
            }
        }
        content()
    }
}

@Composable
internal fun SectionHeadlineBlock(
    headline: SectionHeadline,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
    ) {
        Text(
            text = headline.value,
            style = DeckMonoNumeric,
            color = DeckText,
            maxLines = 1,
            softWrap = false,
        )
        Text(
            text = headline.caption,
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        headline.usedPercent?.let { percent ->
            Meter(
                usedPercent = percent,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = DeckSpacing.xs),
            )
        }
    }
}

/** Rows as label on the left and value on the right, with a hairline between rows. */
@Composable
internal fun SectionRowList(
    rows: List<SectionRow>,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        rows.forEachIndexed { index, row ->
            if (index > 0) {
                HorizontalDivider(color = DeckHairline, thickness = 1.dp)
            }
            SectionRowItem(row)
        }
    }
}

@Composable
private fun SectionRowItem(row: SectionRow) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 40.dp)
            .padding(vertical = DeckSpacing.xs),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
        ) {
            Text(
                text = row.note?.let { note ->
                    buildAnnotatedString {
                        append(row.label)
                        withStyle(SpanStyle(color = DeckFaintMuted)) {
                            append(" $note")
                        }
                    }
                } ?: AnnotatedString(row.label),
                style = MaterialTheme.typography.bodyMedium,
                color = DeckMuted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = row.value,
                style = DeckMonoSmall,
                color = row.level?.let { temperatureColor(it) } ?: DeckText,
                maxLines = 1,
                softWrap = false,
                textAlign = TextAlign.End,
            )
        }
        row.usedPercent?.let { percent ->
            Meter(
                usedPercent = percent,
                modifier = Modifier.fillMaxWidth(),
                colorOverride = row.meterLevel?.let { meterLevelColor(it) },
            )
        }
    }
}

internal fun meterLevelColor(level: MeterLevel): Color = when (level) {
    MeterLevel.NORMAL -> DeckPrimary
    MeterLevel.WARM -> DeckWarning
    MeterLevel.HOT -> DeckDanger
}

/**
 * Secondary sensors in one card. Collapsed by default; the header is a 48dp button that toggles
 * the list and remembers its state across configuration changes.
 */
@Composable
internal fun OtherSensorsCard(
    groups: List<OtherGroup>,
    modifier: Modifier = Modifier,
) {
    var expanded by rememberSaveable { mutableStateOf(false) }
    val count = groups.sumOf { it.rows.size }
    DeckCard(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(horizontal = DeckSpacing.lg, vertical = DeckSpacing.xs),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .semantics { stateDescription = if (expanded) "Expanded" else "Collapsed" }
                .clickable(role = Role.Button) { expanded = !expanded },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Text(
                text = "Other sensors",
                style = MaterialTheme.typography.titleSmall,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = count.toString(),
                style = DeckMonoSmall,
                color = DeckMuted,
                maxLines = 1,
            )
            ChevronIcon(
                expanded = expanded,
                modifier = Modifier.size(18.dp),
            )
        }
        if (expanded) {
            groups.forEach { group ->
                DeckMicroLabel(
                    text = group.title,
                    modifier = Modifier.padding(top = DeckSpacing.sm),
                )
                SectionRowList(rows = group.rows)
            }
        }
    }
}

@Composable
private fun ChevronIcon(
    expanded: Boolean,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier = modifier) {
        val strokeWidth = 1.6.dp.toPx()
        val armY = if (expanded) size.height * 0.62f else size.height * 0.38f
        val tipY = if (expanded) size.height * 0.38f else size.height * 0.62f
        val left = Offset(size.width * 0.2f, armY)
        val tip = Offset(size.width * 0.5f, tipY)
        val right = Offset(size.width * 0.8f, armY)
        drawLine(color = DeckMuted, start = left, end = tip, strokeWidth = strokeWidth, cap = StrokeCap.Round)
        drawLine(color = DeckMuted, start = tip, end = right, strokeWidth = strokeWidth, cap = StrokeCap.Round)
    }
}
