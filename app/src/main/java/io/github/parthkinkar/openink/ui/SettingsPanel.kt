package io.github.parthkinkar.openink.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.parthkinkar.openink.help.Feature
import io.github.parthkinkar.openink.settings.AppSettings
import io.github.parthkinkar.openink.settings.SettingsRepository
import kotlinx.coroutines.delay

/** The section shown last, until the app is closed. */
private var lastPanelCategory = SettingsCategory.TOOLBAR

/**
 * Settings inside a notebook: a panel over the page, with the sections that matter while writing
 * ([InNotebookCategories]) on the left and the chosen one on the right, the same pages as in the
 * library's Settings ([WritingSettings]). Search finds every setting; one that isn't in the panel
 * opens the full Settings. In a narrow window the sections are a row of chips.
 */
@Composable
fun SettingsPanel(
    settings: AppSettings,
    repo: SettingsRepository,
    onClose: () -> Unit,
    onOpenAllSettings: () -> Unit = {},
) {
    // Opened from a found feature: its row lights up, a little longer as the page is new to the eye.
    val jumpedTo = remember { FeatureJump.takeSetting()?.let { id -> settingsSearchIndex().firstOrNull { it.id == id && it.category in InNotebookCategories } } }
    var category by remember { mutableStateOf(jumpedTo?.category ?: lastPanelCategory) }
    var lit by remember { mutableStateOf(jumpedTo?.id) }
    var query by remember { mutableStateOf("") }
    var shownFeature by remember { mutableStateOf<Feature?>(null) }
    val focus = LocalFocusManager.current
    val (found, features) = rememberSettingsSearch(query)

    LaunchedEffect(category) { lastPanelCategory = category }
    LaunchedEffect(lit) {
        if (lit != null) {
            delay(if (lit == jumpedTo?.id) 2400L else 1100L)
            lit = null
        }
    }
    shownFeature?.let { f -> FeatureDialog(f, onDismiss = { shownFeature = null }) }

    val onPick: (SettingsSearchEntry) -> Unit = { entry ->
        focus.clearFocus()
        if (entry.category in InNotebookCategories) { category = entry.category; lit = entry.id } else FeatureJump.setting = entry.id
    }
    val search: @Composable (Modifier) -> Unit = { m ->
        OiSearchField(query = query, onQuery = { query = it }, placeholder = "Search settings", height = 40.dp, modifier = m)
    }
    val results: @Composable (onPicked: () -> Unit) -> Unit = { onPicked ->
        if (found.isEmpty() && features.isEmpty()) SettingsNoSearchResults(query)
        found.forEach { entry -> SettingsSearchResultRow(entry = entry, query = query, selected = lit == entry.id, onClick = { onPick(entry); onPicked() }) }
        SettingsFoundFeatures(features) { if (!goStraight(it)) shownFeature = it }
    }

    OverlayPanel("Settings", onClose, maxWidth = 1000.dp) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val space = this.maxWidth
            if (space >= 640.dp) Row(Modifier.fillMaxSize()) {
                Column(
                    Modifier.width(if (space >= 900.dp) 264.dp else 236.dp).fillMaxHeight().padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    search(Modifier.fillMaxWidth())
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        if (query.isNotBlank()) results {}
                        else InNotebookCategories.forEach { cat -> SettingsCategoryItem(SettingsCategoryMeta(cat), selected = cat == category, onClick = { category = cat }) }
                    }
                    AllSettingsRow(onOpenAllSettings)
                }
                Box(Modifier.width(1.dp).fillMaxHeight().background(Oi.colors.outline))
                Page(category, settings, repo, lit, Modifier.weight(1f))
            } else Column(Modifier.fillMaxSize()) {
                search(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp))
                if (query.isNotBlank()) {
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) { results { query = "" } }
                } else {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        InNotebookCategories.forEach { cat -> SectionChip(cat, cat == category) { category = cat } }
                    }
                    Page(category, settings, repo, lit, Modifier.weight(1f))
                    AllSettingsRow(onOpenAllSettings)
                }
            }
        }
    }
}

/** One section with its name above it. */
@Composable
private fun Page(category: SettingsCategory, settings: AppSettings, repo: SettingsRepository, lit: String?, modifier: Modifier) {
    key(category) { // each section starts at its top
        Column(
            modifier.fillMaxHeight().fillMaxWidth().background(Oi.colors.bg).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(category.title, style = OiType.Section, color = Oi.colors.text)
            WritingSettings(category, settings, repo, lit)
        }
    }
}

/** To the full page, for the rest: sync, AI, focus, storage. */
@Composable
private fun AllSettingsRow(onClick: () -> Unit) {
    val c = Oi.colors
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable(onClick = onClick).padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        SymIcon(Sym.Settings, size = 20.dp, tint = c.primary)
        Column(Modifier.weight(1f)) {
            Text("All settings", style = aiText(14f, FontWeight.SemiBold), color = c.primary)
            Text("Drive, AI, Focus…", style = aiText(12f), color = c.textMuted, maxLines = 1)
        }
        SymIcon(Sym.ChevronRight, size = 18.dp, tint = c.textMuted)
    }
}

@Composable
private fun SectionChip(category: SettingsCategory, selected: Boolean, onClick: () -> Unit) {
    val c = Oi.colors
    Row(
        Modifier.flashScrollTarget(selected).height(44.dp).clip(RoundedCornerShape(22.dp)).background(if (selected) c.primarySoft else c.field).clickable(onClick = onClick).padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        SymIcon(category.sym, size = 18.dp, tint = if (selected) c.onPrimarySoft else c.textMuted, filled = selected)
        Text(category.title, style = aiText(13.5f, FontWeight.Medium).copy(fontSize = 13.5.sp), color = if (selected) c.onPrimarySoft else c.text, maxLines = 1)
    }
}
