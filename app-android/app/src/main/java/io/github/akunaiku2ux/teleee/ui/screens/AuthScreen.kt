package io.github.akunaiku2ux.teleee.ui.screens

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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.Validators
import io.github.akunaiku2ux.teleee.ui.components.QrCodeImage
import io.github.akunaiku2ux.teleee.ui.components.SecretField
import io.github.akunaiku2ux.teleee.ui.components.errorMessage
import io.github.akunaiku2ux.teleee.viewmodel.AuthStep
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel
import kotlinx.coroutines.delay

/**
 * Auth wizard (BAB 8.2 + 37.1): phone → code → optional password, or QR tab.
 * Real rpc errors surface through [errorMessage]; nothing is swallowed into
 * a vague failure. Codes/passwords are never persisted or logged.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AuthScreen(
    vm: TeleeeViewModel,
    ghostMode: Boolean,
    onBack: () -> Unit,
    onDone: () -> Unit,
) {
    val auth by vm.auth.collectAsState()
    var phoneTab by remember { mutableStateOf(true) }
    var code by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var phoneError by remember { mutableStateOf(false) }
    var codeError by remember { mutableStateOf(false) }
    var showForgot by remember { mutableStateOf(false) }
    var resendCountdown by remember { mutableStateOf(0) }

    LaunchedEffect(Unit) { vm.resetAuth() }
    LaunchedEffect(auth.qrChallenge) {
        if (auth.qrChallenge != null) {
            // Auto-refresh once per expiry (G1.3, ADR 0144): at zero the
            // token renews in place instead of dropping to the placeholder.
            // Success replaces the challenge (restarting this effect via
            // its key); failure stops the loop with the error shown and
            // the manual refresh button in charge — never a retry hammer.
            var autoRefreshed = false
            while (true) {
                delay(1_000)
                vm.tickQrCountdown()
                val state = vm.auth.value
                if (state.qrChallenge == null) break
                if (state.qrCountdownSeconds > 0) {
                    autoRefreshed = false
                } else if (!state.busy && !autoRefreshed) {
                    autoRefreshed = true
                    vm.refreshQrToken()
                } else if (autoRefreshed && !state.busy) {
                    break
                }
            }
        }
    }
    // Countdown starts on confirmed sends only (G1.4): a failed resend
    // leaves the button enabled with the error shown, instead of
    // implying a code is on its way for 30 seconds.
    LaunchedEffect(auth.loginCodeSends) {
        if (auth.loginCodeSends > 0) resendCountdown = 30
    }
    LaunchedEffect(resendCountdown) {
        if (resendCountdown > 0) {
            delay(1_000)
            resendCountdown -= 1
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        if (ghostMode) {
                            stringResource(R.string.auth_ghost_title)
                        } else {
                            stringResource(R.string.auth_title_phone)
                        },
                    )
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.auth_back))
                    }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(20.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (ghostMode) {
                Text(
                    stringResource(R.string.auth_ghost_body),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                SegmentedButton(
                    selected = phoneTab,
                    onClick = { phoneTab = true },
                    shape = SegmentedButtonDefaults.itemShape(0, 2),
                ) { Text(stringResource(R.string.auth_tab_phone)) }
                SegmentedButton(
                    selected = !phoneTab,
                    onClick = {
                        phoneTab = false
                        if (auth.qrChallenge == null && !auth.busy) vm.refreshQrToken()
                    },
                    shape = SegmentedButtonDefaults.itemShape(1, 2),
                ) { Text(stringResource(R.string.auth_tab_qr)) }
            }

            auth.error?.let { error ->
                Text(
                    errorMessage(error),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }

            if (!phoneTab) {
                Text(stringResource(R.string.auth_qr_title), style = MaterialTheme.typography.titleMedium)
                Text(
                    stringResource(R.string.auth_qr_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    val qr = auth.qrChallenge
                    if (qr != null) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            QrCodeImage(qr.loginUrl, Modifier.size(220.dp))
                            Text(
                                qr.loginUrl,
                                fontFamily = FontFamily.Monospace,
                                style = MaterialTheme.typography.bodySmall,
                                modifier = Modifier.padding(top = 8.dp),
                            )
                        }
                    } else {
                        Text(
                            stringResource(R.string.auth_qr_placeholder),
                            fontFamily = FontFamily.Monospace,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
                if (auth.qrChallenge != null) {
                    Text(
                        stringResource(R.string.auth_qr_expires_in, auth.qrCountdownSeconds),
                        style = MaterialTheme.typography.labelMedium,
                    )
                }
                Button(
                    onClick = { vm.refreshQrToken() },
                    enabled = !auth.busy,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(stringResource(R.string.auth_qr_refresh)) }
            } else {
                when (auth.step) {
                    AuthStep.PHONE -> {
                        OutlinedTextField(
                            value = auth.phone,
                            onValueChange = {
                                vm.setAuthPhone(it)
                                phoneError = false
                            },
                            label = { Text(stringResource(R.string.auth_phone_label)) },
                            supportingText = {
                                Text(
                                    if (phoneError) {
                                        stringResource(R.string.auth_phone_error)
                                    } else {
                                        stringResource(R.string.auth_phone_hint)
                                    },
                                )
                            },
                            isError = phoneError,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Button(
                            onClick = {
                                if (Validators.isValidPhone(auth.phone)) {
                                    vm.setAuthPhone(Validators.normalizePhone(auth.phone))
                                    vm.sendLoginCode()
                                } else {
                                    phoneError = true
                                }
                            },
                            enabled = !auth.busy,
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(stringResource(R.string.auth_get_code)) }
                    }
                    AuthStep.CODE -> {
                        Text(
                            stringResource(R.string.auth_code_hint),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedTextField(
                            value = code,
                            onValueChange = {
                                code = it.filter { ch -> ch.isDigit() }
                                codeError = false
                            },
                            label = { Text(stringResource(R.string.auth_code_label)) },
                            isError = codeError,
                            supportingText = {
                                if (codeError) Text(stringResource(R.string.auth_code_error))
                            },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Button(
                            onClick = {
                                if (Validators.isValidLoginCode(code)) {
                                    vm.verifyLoginCode(code)
                                    code = ""
                                } else {
                                    codeError = true
                                }
                            },
                            enabled = !auth.busy,
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(stringResource(R.string.auth_verify_code)) }
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            TextButton(
                                onClick = {
                                    vm.resetAuth()
                                    phoneTab = true
                                },
                            ) { Text(stringResource(R.string.auth_back)) }
                            TextButton(
                                onClick = { vm.sendLoginCode() },
                                enabled = resendCountdown == 0 && !auth.busy,
                            ) {
                                Text(
                                    if (resendCountdown > 0) {
                                        androidx.compose.ui.res.pluralStringResource(
                                            R.plurals.resend_in_seconds,
                                            resendCountdown,
                                            resendCountdown,
                                        )
                                    } else {
                                        stringResource(R.string.auth_resend)
                                    },
                                )
                            }
                        }
                    }
                    AuthStep.PASSWORD -> {
                        SecretField(
                            value = password,
                            onValueChange = { password = it },
                            label = stringResource(R.string.auth_password_label),
                            showLabel = stringResource(R.string.common_show_secret),
                            hideLabel = stringResource(R.string.common_hide_secret),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Text(
                            stringResource(R.string.auth_password_hint),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Button(
                            onClick = {
                                vm.submitPassword(password)
                                password = ""
                            },
                            enabled = !auth.busy && password.isNotEmpty(),
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(stringResource(R.string.auth_sign_in)) }
                        TextButton(onClick = { showForgot = true }) {
                            Text(stringResource(R.string.auth_forgot_password))
                        }
                    }
                    AuthStep.DONE -> {
                        Text(stringResource(R.string.auth_done_title), style = MaterialTheme.typography.titleLarge)
                        Text(
                            stringResource(R.string.auth_done_body),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.height(8.dp))
                        Button(onClick = onDone, modifier = Modifier.fillMaxWidth()) {
                            Text(stringResource(R.string.auth_enter_app))
                        }
                    }
                }
            }
        }
    }

    if (showForgot) {
        AlertDialog(
            onDismissRequest = { showForgot = false },
            title = { Text(stringResource(R.string.auth_forgot_password)) },
            text = { Text(stringResource(R.string.auth_forgot_body)) },
            confirmButton = {
                TextButton(onClick = { showForgot = false }) {
                    Text(stringResource(R.string.common_close))
                }
            },
        )
    }
}
