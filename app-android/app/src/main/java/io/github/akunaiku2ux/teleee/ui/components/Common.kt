package io.github.akunaiku2ux.teleee.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.ConnectionSubstateUi
import io.github.akunaiku2ux.teleee.core.EngineUiState
import io.github.akunaiku2ux.teleee.core.ErrorLocalizer
import io.github.akunaiku2ux.teleee.core.ErrorMessageKey
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.ui.theme.LocalSemanticColors

enum class PillKind { TEST, READ_ONLY, OFFLINE, OK, NEUTRAL }

@Composable
fun StatusPill(label: String, kind: PillKind, modifier: Modifier = Modifier) {
    val semantics = LocalSemanticColors.current
    val (container, content, icon) = when (kind) {
        PillKind.TEST, PillKind.READ_ONLY ->
            Triple(semantics.cautionContainer, semantics.caution, Icons.Filled.Lock)
        PillKind.OFFLINE ->
            Triple(semantics.dangerContainer, semantics.danger, Icons.Filled.Warning)
        PillKind.OK ->
            Triple(semantics.pqcContainer, semantics.pqc, Icons.Filled.Info)
        PillKind.NEUTRAL ->
            Triple(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.colorScheme.onSurfaceVariant, Icons.Filled.Info)
    }
    Surface(
        modifier = modifier.semantics { contentDescription = label },
        color = container,
        contentColor = content,
        shape = RoundedCornerShape(50),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(14.dp), tint = content)
            Text(label, style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        modifier = modifier,
        style = MaterialTheme.typography.titleSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.primary,
    )
}

@Composable
fun EmptyState(
    icon: ImageVector,
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(
            icon,
            contentDescription = null,
            modifier = Modifier.size(40.dp),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(12.dp))
        Text(title, style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(6.dp))
        Text(
            body,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(12.dp))
            Button(onClick = onAction) { Text(actionLabel) }
        }
    }
}

@Composable
fun LoadingState(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            CircularProgressIndicator()
            Spacer(Modifier.height(12.dp))
            Text(stringResource(R.string.common_loading))
        }
    }
}

/** Localized engine-error copy. The raw engine text is never shown (BAB 22). */
@Composable
fun errorMessage(error: UiError): String {
    return when (ErrorLocalizer.keyFor(error)) {
        ErrorMessageKey.NETWORK -> stringResource(R.string.err_network)
        ErrorMessageKey.RATE_LIMIT -> {
            val seconds = (error as UiError.RateLimit).seconds
            pluralStringResource(R.plurals.rate_limit_seconds, seconds.toInt(), seconds)
        }
        ErrorMessageKey.AUTHENTICATION -> stringResource(R.string.err_authentication)
        ErrorMessageKey.PERMISSION -> stringResource(R.string.err_permission)
        ErrorMessageKey.NOT_FOUND -> stringResource(R.string.err_not_found)
        ErrorMessageKey.CONFLICT -> stringResource(R.string.err_conflict)
        ErrorMessageKey.INTEGRITY -> stringResource(R.string.err_integrity)
        ErrorMessageKey.CRYPTO -> stringResource(R.string.err_crypto)
        ErrorMessageKey.STORAGE_FULL -> stringResource(R.string.err_storage_full)
        ErrorMessageKey.DATABASE -> stringResource(R.string.err_database)
        ErrorMessageKey.READ_ONLY -> stringResource(R.string.err_read_only)
        ErrorMessageKey.CANCELLED -> stringResource(R.string.err_cancelled)
        ErrorMessageKey.INVALID_ARGUMENT -> stringResource(R.string.err_invalid_argument)
        ErrorMessageKey.UNSUPPORTED -> stringResource(R.string.err_unsupported)
        ErrorMessageKey.NOT_IMPLEMENTED -> {
            val notImpl = error as UiError.NotImplemented
            stringResource(R.string.err_not_implemented, notImpl.operation, notImpl.targetWave)
        }
        ErrorMessageKey.INVALID_STATE -> stringResource(R.string.err_invalid_state)
        ErrorMessageKey.INTERNAL -> stringResource(
            R.string.err_internal,
            ErrorLocalizer.codeFor(error),
        )
        ErrorMessageKey.NATIVE_MISSING -> stringResource(R.string.err_native_missing)
    }
}

@Composable
fun ErrorState(
    error: UiError,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val semantics = LocalSemanticColors.current
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            Icons.Filled.Warning,
            contentDescription = null,
            modifier = Modifier.size(36.dp),
            tint = semantics.danger,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            errorMessage(error),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(12.dp))
        Button(onClick = onRetry) { Text(stringResource(R.string.common_retry)) }
    }
}

@Composable
fun SettingRow(
    icon: ImageVector,
    title: String,
    subtitle: String? = null,
    value: String? = null,
    showChevron: Boolean = true,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        color = Color.Transparent,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
            )
            Spacer(Modifier.size(16.dp))
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.bodyLarge)
                if (subtitle != null) {
                    Text(
                        subtitle,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            if (value != null) {
                Text(
                    value,
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (showChevron) {
                Icon(
                    Icons.AutoMirrored.Filled.ArrowForward,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

/**
 * Secret text field: password keyboard without learning, hidden by default,
 * cleared by the caller after submit (BAB 8.2, 19.2).
 *
 * Built on [OutlinedSecureTextField] (G4.12, ADR 0131) — the deprecated
 * `PasswordVisualTransformation` flavor is gone. The caller-facing
 * value/onValueChange contract is unchanged; internally the caller-owned
 * value is bridged into the field state behind an equality guard, so
 * keystroke round-trips never reset the cursor while programmatic clears
 * (after submit) still reach the field. The field state is plain
 * `remember`, never saveable: secrets are not written to saved state.
 * Hidden is [TextObfuscationMode.Hidden] (not System), preserving the
 * previous always-masked semantics.
 */
@Composable
fun SecretField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    showLabel: String,
    hideLabel: String,
    modifier: Modifier = Modifier,
    errorText: String? = null,
) {
    var visible by remember { mutableStateOf(false) }
    val latestOnValueChange by rememberUpdatedState(onValueChange)
    val latestValue by rememberUpdatedState(value)
    val state = remember { TextFieldState(value) }
    // Field -> caller: forward committed text changes. The equality guard
    // swallows the echo of caller-originated syncs below (no loops).
    LaunchedEffect(state) {
        snapshotFlow { state.text.toString() }.collect { newText ->
            if (newText != latestValue) latestOnValueChange(newText)
        }
    }
    // Caller -> field: mirror programmatic changes (e.g. cleared after
    // submit). Keystroke round-trips arrive here with state already equal.
    LaunchedEffect(value) {
        if (state.text.toString() != value) {
            state.edit { replace(0, length, value) }
        }
    }
    Column(modifier) {
        OutlinedSecureTextField(
            state = state,
            label = { Text(label) },
            isError = errorText != null,
            textObfuscationMode = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.Hidden,
            keyboardOptions = KeyboardOptions(
                keyboardType = if (visible) KeyboardType.PasswordVisible else KeyboardType.Password,
            ),
            trailingIcon = {
                TextButton(onClick = { visible = !visible }) {
                    Text(if (visible) hideLabel else showLabel)
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        if (errorText != null) {
            Text(
                errorText,
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(start = 16.dp, top = 4.dp),
            )
        }
    }
}

/**
 * Human-readable engine state label shared by Lab and About
 * (G1.6, ADR 0148): previously Lab-private, About showed the raw
 * enum name instead. UNKNOWN renders as an ellipsis — never a
 * guessed state.
 */
@Composable
fun engineStateLabel(state: EngineUiState): String = when (state) {
    EngineUiState.NEW -> stringResource(R.string.status_new)
    EngineUiState.READY -> stringResource(R.string.status_ready)
    EngineUiState.STOPPED -> stringResource(R.string.status_stopped)
    EngineUiState.UNKNOWN -> "…"
}

/**
 * Human-readable connection substate for the Lab header (G1.13):
 * NotConnected is the honest default, never rendered as Ready.
 */
@Composable
fun connectionSubstateLabel(substate: ConnectionSubstateUi): String = when (substate) {
    ConnectionSubstateUi.NOT_CONNECTED -> stringResource(R.string.status_not_connected)
    ConnectionSubstateUi.HANDSHAKING -> stringResource(R.string.status_handshaking)
    ConnectionSubstateUi.INITIALIZING -> stringResource(R.string.status_initializing)
    ConnectionSubstateUi.READY -> stringResource(R.string.status_ready)
}
