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
        when (intent?.action) {
            Intent.ACTION_SEND -> {
                val text = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim().orEmpty()
                if (text.isNotEmpty()) app.offerSharedText(text)
            }
            Intent.ACTION_VIEW -> {
                val data = intent.dataString?.trim().orEmpty()
                if (data.startsWith("magnet:", ignoreCase = true)) {
                    app.offerSharedText(data)
                }
            }
        }
    }
}
