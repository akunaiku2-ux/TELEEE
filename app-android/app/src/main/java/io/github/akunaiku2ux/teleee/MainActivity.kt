package io.github.akunaiku2ux.teleee

import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.akunaiku2ux.teleee.ui.navigation.TeleeeRoot
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleIncomingIntent(intent)
        val app = application as TeleeeApplication
        setContent {
            val vm: TeleeeViewModel = viewModel(factory = TeleeeViewModel.factory(app))
            val prefsUi by vm.prefsUi.collectAsState()
            LaunchedEffect(prefsUi.flagSecure) {
                if (prefsUi.flagSecure) {
                    window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
                } else {
                    window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
                }
            }
            Surface(Modifier.fillMaxSize()) {
                TeleeeRoot(vm = vm)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    /**
     * SEND text and VIEW magnet: links are untrusted input (BAB 24). They are
     * only placed in the shared-text slot after scheme/length validation;
     * nothing is fetched or executed automatically.
     */
    private fun handleIncomingIntent(intent: Intent?) {
        val app = application as? TeleeeApplication ?: return
        val sharedText = sharedTextFromIntent(
            action = intent?.action,
            extraText = intent?.getStringExtra(Intent.EXTRA_TEXT),
            dataString = intent?.dataString,
        )
        if (sharedText != null) app.offerSharedText(sharedText)
    }
}

/**
 * Pure acceptance decision for incoming share intents (G4.17, ADR 0140;
 * extracted verbatim from `handleIncomingIntent` so the untrusted-input
 * rules are unit-pinnable without Android classes). Returns the trimmed
 * text to offer, or null to ignore the intent:
 * - SEND: any non-blank EXTRA_TEXT (the dialog only previews/copies it;
 *   length is capped downstream in `offerSharedText`).
 * - VIEW: only `magnet:` URIs (after trimming, case-insensitive scheme).
 * - anything else (including null action): ignored.
 */
internal fun sharedTextFromIntent(
    action: String?,
    extraText: String?,
    dataString: String?,
): String? = when (action) {
    Intent.ACTION_SEND -> extraText?.trim()?.takeIf { it.isNotEmpty() }
    Intent.ACTION_VIEW -> dataString?.trim()?.takeIf { it.startsWith("magnet:", ignoreCase = true) }
    else -> null
}
