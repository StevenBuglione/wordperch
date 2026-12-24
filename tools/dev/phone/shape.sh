#!/system/bin/sh
# Runs as root inside the base phone, once: iPhone-like safe areas and a quiet, still system.
f() { cmd overlay fabricate --target android --name "$1" "android:$2" "$3" "$4"; cmd overlay enable --user 0 com.android.shell:"$1"; }
cmd overlay enable-exclusive --user 0 --category com.android.internal.systemui.navbar.gestural
SHAPE="M -63,0 L 63,0 L 63,62 L -63,62 Z @bottom M -70,0 L 70,0 L 70,-34 L -70,-34 Z @dp"
f WpCutout string/config_mainBuiltInDisplayCutout string "$SHAPE"
f WpCutoutRect string/config_mainBuiltInDisplayCutoutRectApproximation string "$SHAPE"
settings put global window_animation_scale 1
settings put global transition_animation_scale 1
settings put global animator_duration_scale 1
settings put global stay_on_while_plugged_in 7
settings put system screen_off_timeout 2147483647
settings put global device_provisioned 1
settings put secure user_setup_complete 1
settings put secure immersive_mode_confirmations confirmed
settings put global heads_up_notifications_enabled 0
settings put system screen_brightness 255
settings put global package_verifier_enable 0
settings put secure show_ime_with_hard_keyboard 1
settings put system accelerometer_rotation 0
settings put global wifi_scan_always_enabled 0
locksettings set-disabled true
wm dismiss-keyguard
settings put global sysui_demo_allowed 1
