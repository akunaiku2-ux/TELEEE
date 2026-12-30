package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.Validators
import io.github.akunaiku2ux.teleee.data.Environment
import io.github.akunaiku2ux.teleee.ui.components.SecretField
import io.github.akunaiku2ux.teleee.ui.theme.LocalSemanticColors
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel
import androidx.compose.foundation.layout.size

/**
 * Onboarding (BAB 8.1): honest 3-point pitch, personal api_id/api_hash,
 * explicit TEST vs Production choice, unofficial-client risk note.
 * No permission is requested here. The API hash is held in memory only.
 */
@Composable
fun OnboardingScreen(
    vm: TeleeeViewModel,
    onHaveAccount: () -> Unit,
    onCompleted: () -> Unit,
) {
    val onboarding by vm.onboarding.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    var apiIdError by remember { mutableStateOf(false) }
    var apiHashError by remember { mutableStateOf(false) }
    var showCredentialsHelp by remember { mutableStateOf(false) }
    val semantics = LocalSemanticColors.current
    BackHandler { onHaveAccount() }

    Scaffold { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(20.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(stringResource(R.string.onboarding_title), style = MaterialTheme.typography.headlineMedium)
            Text(
                stringResource(R.string.onboarding_subtitle),
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(4.dp))
            Row(Modifier.fillMaxWidth()) {
                Icon(Icons.Filled.Lock, contentDescription = null, tint = semantics.pqc)
                Spacer(Modifier.size(10.dp))
                Text(stringResource(R.string.onboarding_point_chat), Modifier.weight(1f))
            }
            Row(Modifier.fillMaxWidth()) {
                Icon(Icons.Filled.Home, contentDescription = null, tint = semantics.pqc)
                Spacer(Modifier.size(10.dp))
                Text(stringResource(R.string.onboarding_point_drive), Modifier.weight(1f))
            }
            Row(Modifier.fillMaxWidth()) {
                Icon(Icons.Filled.Info, contentDescription = null, tint = semantics.active)
                Spacer(Modifier.size(10.dp))
                Text(stringResource(R.string.onboarding_point_lab), Modifier.weight(1f))
            }

            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = onboarding.apiId,
                onValueChange = {
                    vm.setOnboardingApiId(it)
                    apiIdError = false
                },
                label = { Text(stringResource(R.string.onboarding_api_id_label)) },
                supportingText = {
                    Text(
                        if (apiIdError) {
                            stringResource(R.string.onboarding_api_id_error)
                        } else {
                            stringResource(R.string.onboarding_api_id_hint)
                        },
                    )
                },
                isError = apiIdError,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            SecretField(
                value = onboarding.apiHash,
                onValueChange = {
                    vm.setOnboardingApiHash(it)
                    apiHashError = false
                },
                label = stringResource(R.string.onboarding_api_hash_label),
                showLabel = stringResource(R.string.onboarding_api_hash_show),
                hideLabel = stringResource(R.string.onboarding_api_hash_hide),
                errorText = if (apiHashError) stringResource(R.string.onboarding_api_hash_error) else null,
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                stringResource(R.string.onboarding_api_hash_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            TextButton(onClick = { showCredentialsHelp = true }) {
                Text(stringResource(R.string.onboarding_get_credentials))
            }

            Text(stringResource(R.string.onboarding_env_label), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = prefs.environment == Environment.PRODUCTION,
                    onClick = { vm.selectEnvironment(Environment.PRODUCTION) },
                    label = { Text(stringResource(R.string.onboarding_env_production)) },
                )
                FilterChip(
                    selected = prefs.environment == Environment.TEST,
                    onClick = { vm.selectEnvironment(Environment.TEST) },
                    label = { Text(stringResource(R.string.onboarding_env_test)) },
                )
            }
            Text(
                stringResource(R.string.onboarding_env_test_note),
                style = MaterialTheme.typography.bodySmall,
                color = semantics.caution,
            )
            Text(
                stringResource(R.string.onboarding_risk_note),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                stringResource(R.string.onboarding_saved_note),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Spacer(Modifier.height(8.dp))
            Button(
                onClick = {
                    val apiIdOk = Validators.isValidApiId(onboarding.apiId)
                    val apiHashOk = Validators.isValidApiHash(onboarding.apiHash)
                    apiIdError = !apiIdOk
                    apiHashError = !apiHashOk
                    if (apiIdOk && apiHashOk) {
                        vm.completeOnboarding()
                        onCompleted()
                    }
                },
                enabled = !onboarding.busy,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.onboarding_continue))
            }
            TextButton(onClick = onHaveAccount, modifier = Modifier.fillMaxWidth()) {
                Text(stringResource(R.string.onboarding_have_account))
            }
        }
    }

    if (showCredentialsHelp) {
        AlertDialog(
            onDismissRequest = { showCredentialsHelp = false },
            title = { Text(stringResource(R.string.onboarding_get_credentials)) },
            text = { Text(stringResource(R.string.onboarding_get_credentials_body)) },
            confirmButton = {
                TextButton(onClick = { showCredentialsHelp = false }) {
                    Text(stringResource(R.string.common_close))
                }
            },
        )
    }
}

