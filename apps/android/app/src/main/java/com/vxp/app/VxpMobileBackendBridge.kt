package com.vxp.app

import com.vxp.mobilebackend.mobileBackendStatus
import com.vxp.mobilebackend.startMobileBackend
import com.vxp.mobilebackend.stopMobileBackend

/** Puente generado por scripts/build-mobile-rust.sh para el backend primario. */
object VxpMobileBackendBridge {
    fun start(databasePath: String, bindAddress: String): String =
        startMobileBackend(databasePath, bindAddress)

    fun stop() = stopMobileBackend()

    fun status(): String = mobileBackendStatus()
}
