package io.github.parthkinkar.openink.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.material.icons.outlined.Tune
import io.github.parthkinkar.openink.model.PageStyle
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.outlined.AllInclusive
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import io.github.parthkinkar.openink.model.Folder
import io.github.parthkinkar.openink.model.NotebookKind
import io.github.parthkinkar.openink.model.PageTemplate
import io.github.parthkinkar.openink.storage.LibraryRepository

/** "Delete this page?": title, explanation, Cancel and the action ([danger] = red, else `primary`). */
@Composable
fun ConfirmDialog(
    title: String,
    message: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    danger: Boolean = true,
) {
    OiDialog(onDismiss = onDismiss, width = 440.dp, gap = 14.dp) {
        DlgTitle(title, size = 20f)
        DlgText(message, size = 14f)
        DlgActions {
            DlgButton("Cancel", onDismiss, DlgKind.Secondary)
            DlgButton(confirmLabel, onConfirm, if (danger) DlgKind.Danger else DlgKind.Primary)
        }
    }
}

/** Asks for a name (new folder, rename). The text starts selected so typing replaces it. */
@Composable
fun NameDialog(
    title: String,
    initial: String,
    confirmLabel: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
    extraContent: @Composable () -> Unit = {},
) {
    var value by remember { mutableStateOf(TextFieldValue(initial, TextRange(0, initial.length))) }
    NameDialog(title, value, { value = it }, confirmLabel, onConfirm, onDismiss, extraContent)
}

/** [NameDialog] whose text is kept by the caller (so it survives the dialog being hidden for a while). */
@Composable
private fun NameDialog(
    title: String,
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    confirmLabel: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
    extraContent: @Composable () -> Unit,
) {
    val focus = remember { FocusRequester() }
    val valid = value.text.isNotBlank()
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                OutlinedTextField(
                    value = value,
                    onValueChange = onValueChange,
                    singleLine = true,
                    label = { Text("Name") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { if (valid) onConfirm(value.text) }),
                    modifier = Modifier.fillMaxWidth().focusRequester(focus),
                )
                extraContent()
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(value.text) }, enabled = valid) { Text(confirmLabel) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
    LaunchedEffect(Unit) { focus.requestFocus() }
}

/**
 * Picks a destination folder for a move. Shows the whole folder tree, indented by depth.
 * [excluded] folders (the folder being moved and everything inside it) can't be picked.
 */
@Composable
fun MoveDialog(
    itemName: String,
    library: LibraryRepository.State,
    currentFolderId: String?,
    excluded: Set<String>,
    onMove: (String?) -> Unit,
    onDismiss: () -> Unit,
    /** Dialog title; default "Move "<itemName>" to…". */
    title: String = "Move \"$itemName\" to…",
    /** Whether "Library (top level)" can be picked (not when everything is already there). */
    topLevelEnabled: Boolean = currentFolderId != null,
) {
    // Flatten the tree depth-first so subfolders appear under their parent.
    val rows = remember(library) {
        buildList {
            fun walk(parentId: String?, depth: Int) {
                for (f in library.foldersIn(parentId)) {
                    add(f to depth)
                    walk(f.id, depth + 1)
                }
            }
            walk(null, 1)
        }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            LazyColumn(Modifier.heightIn(max = 420.dp)) {
                item {
                    FolderRow(null, 0, enabled = topLevelEnabled, color = Color.Unspecified) { onMove(null) }
                }
                items(rows, key = { it.first.id }) { (folder, depth) ->
                    val enabled = folder.id !in excluded && folder.id != currentFolderId
                    FolderRow(folder, depth, enabled, library.folderColor(folder)) { onMove(folder.id) }
                }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

@Composable
private fun FolderRow(folder: Folder?, depth: Int, enabled: Boolean, color: Color, onClick: () -> Unit) {
    val alpha = if (enabled) 1f else 0.38f
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(enabled = enabled, onClick = onClick)
            .padding(vertical = 10.dp, horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Spacer(Modifier.width((depth * 20).dp))
        Icon(
            if (folder == null) Icons.Outlined.Home else Icons.Filled.Folder,
            contentDescription = null,
            tint = (if (folder == null) MaterialTheme.colorScheme.primary else color).copy(alpha = alpha),
        )
        Spacer(Modifier.width(12.dp))
        Text(
            folder?.name ?: "Library (top level)",
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha),
        )
    }
}
