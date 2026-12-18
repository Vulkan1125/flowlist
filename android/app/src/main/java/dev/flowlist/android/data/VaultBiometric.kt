package dev.flowlist.android.data

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Android Keystore-backed biometric unlock. The vault key is encrypted with an
 * AES-GCM key that only exists in the Android Keystore and requires a
 * fingerprint or face authentication before each use.
 */
object VaultBiometric {
    private const val ALIAS = "flowlist.vault.biometric"
    private const val PREFS = "flowlist.vault_key"
    private const val IV = "iv"
    private const val DATA = "data"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"

    fun isAvailable(context: Context): Boolean {
        return try {
            BiometricManager.from(context)
                .canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) ==
                BiometricManager.BIOMETRIC_SUCCESS
        } catch (_: Throwable) {
            false
        }
    }

    fun hasSavedKey(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) return false
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val hasData = !prefs.getString(IV, null).isNullOrEmpty() &&
            !prefs.getString(DATA, null).isNullOrEmpty()
        if (!hasData) return false
        return try {
            keystore().containsAlias(ALIAS)
        } catch (_: Throwable) {
            false
        }
    }

    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().apply()
        runCatching {
            val store = keystore()
            if (store.containsAlias(ALIAS)) store.deleteEntry(ALIAS)
        }
    }

    /** Wrap the current vault key with a fresh Keystore key after biometric auth. */
    fun save(
        context: Context,
        vaultKeyBase64: String,
        onResult: (Boolean, String?) -> Unit,
    ) {
        val activity = context.findActivity()
        if (activity == null) {
            onResult(false, "Open Flowlist to turn on biometric unlock.")
            return
        }
        if (!isAvailable(context)) {
            onResult(false, "Set a screen lock and enroll a fingerprint or face first.")
            return
        }
        try {
            if (hasSavedKey(context)) clear(context)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.ENCRYPT_MODE, ensureKey())
            val iv = cipher.iv
            authenticate(
                activity = activity,
                title = "Turn on biometric unlock",
                subtitle = "Confirm to save the vault key on this phone",
                cipher = cipher,
                onSuccess = { authed ->
                    try {
                        val encrypted = authed.doFinal(vaultKeyBase64.toByteArray(Charsets.UTF_8))
                        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                            .edit()
                            .putString(IV, Base64.encodeToString(iv, Base64.NO_WRAP))
                            .putString(DATA, Base64.encodeToString(encrypted, Base64.NO_WRAP))
                            .apply()
                        onResult(true, null)
                    } catch (error: Exception) {
                        clear(context)
                        onResult(false, friendly(error))
                    }
                },
                onError = { message -> onResult(false, message) },
            )
        } catch (error: KeyPermanentlyInvalidatedException) {
            clear(context)
            onResult(false, "Biometrics changed. Unlock with your passphrase and turn biometric unlock on again.")
        } catch (error: Exception) {
            clear(context)
            onResult(false, friendly(error))
        }
    }

    /** Ask for biometrics, decrypt the saved vault key, and hand it to the caller. */
    fun unlock(
        context: Context,
        onKey: (String) -> Unit,
        onError: (String) -> Unit,
    ) {
        val activity = context.findActivity()
        if (activity == null) {
            onError("Open Flowlist to unlock with biometrics.")
            return
        }
        if (!isAvailable(context)) {
            onError("Biometric unlock is not available on this phone.")
            return
        }
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val ivText = prefs.getString(IV, null)
        val dataText = prefs.getString(DATA, null)
        if (ivText.isNullOrEmpty() || dataText.isNullOrEmpty()) {
            onError("Unlock with your passphrase once and turn biometric unlock on.")
            return
        }
        try {
            val store = keystore()
            val key = store.getKey(ALIAS, null) as? SecretKey
            if (key == null) {
                clear(context)
                onError("Biometric unlock is not set up. Unlock with your passphrase first.")
                return
            }
            val iv = Base64.decode(ivText, Base64.NO_WRAP)
            val encrypted = Base64.decode(dataText, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv))
            authenticate(
                activity = activity,
                title = "Unlock Flowlist",
                subtitle = "Use fingerprint or face to unlock your vault",
                cipher = cipher,
                onSuccess = { authed ->
                    try {
                        val plain = authed.doFinal(encrypted)
                        onKey(String(plain, Charsets.UTF_8))
                    } catch (error: Exception) {
                        clear(context)
                        onError(friendly(error))
                    }
                },
                onError = onError,
            )
        } catch (error: KeyPermanentlyInvalidatedException) {
            clear(context)
            onError("Biometrics changed. Unlock with your passphrase and turn biometric unlock on again.")
        } catch (error: Exception) {
            clear(context)
            onError(friendly(error))
        }
    }

    private fun authenticate(
        activity: Activity,
        title: String,
        subtitle: String,
        cipher: Cipher,
        onSuccess: (Cipher) -> Unit,
        onError: (String) -> Unit,
    ) {
        val fragment = activity as? FragmentActivity
        if (fragment == null) {
            onError("Open Flowlist to use biometric unlock.")
            return
        }
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                val authed = result.cryptoObject?.cipher
                if (authed == null) {
                    onError("Biometric unlock could not be completed.")
                } else {
                    onSuccess(authed)
                }
            }

            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                onError(errString.toString().ifBlank { "Biometric unlock was cancelled." })
            }
        }
        val prompt = BiometricPrompt(
            fragment,
            ContextCompat.getMainExecutor(activity),
            callback,
        )
        val info = BiometricPrompt.PromptInfo.Builder()
            .setTitle(title)
            .setSubtitle(subtitle)
            .setNegativeButtonText("Use passphrase")
            .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
            .build()
        prompt.authenticate(info, BiometricPrompt.CryptoObject(cipher))
    }

    private fun ensureKey(): SecretKey {
        val store = keystore()
        val existing = store.getKey(ALIAS, null) as? SecretKey
        if (existing != null) return existing
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
            .apply {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    setUserAuthenticationParameters(
                        0,
                        KeyProperties.AUTH_BIOMETRIC_STRONG,
                    )
                } else {
                    @Suppress("DEPRECATION")
                    setUserAuthenticationValidityDurationSeconds(-1)
                }
            }
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    private fun keystore(): KeyStore =
        KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun friendly(error: Throwable): String = when (error) {
        is KeyPermanentlyInvalidatedException ->
            "Biometrics changed. Unlock with your passphrase and turn biometric unlock on again."
        else -> "Biometric unlock could not be completed."
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
