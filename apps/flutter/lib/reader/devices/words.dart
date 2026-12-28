import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/biometrics.dart';
import '../../data/devices.dart';
import '../../domain/device_groups.dart';
import '../i18n/language.dart';

final _browserOn = RegExp(
  r'^(Edge|Opera|Samsung Internet|Firefox|Chrome|Chromium|Safari)'
  r' on (iPhone|iPad|Android|Chromebook|Windows|Mac|Linux)$',
);

String? deviceSaid(ReaderStrings w, String? name) =>
    switch (_browserOn.firstMatch(name ?? '')) {
      final found? => w.devicesBrowserOn(found[1], found[2]),
      null => name,
    };

String deviceTitle(ReaderStrings w, String? name, SignedInDeviceKind kind) =>
    switch (name) {
      final given? when isEmulatorName(given) => w.devicesEmulator,
      final given? => deviceSaid(w, given),
      null => null,
    } ??
    switch (kind) {
      SignedInDeviceKind.phone => w.devicesPhone,
      SignedInDeviceKind.tablet => w.devicesTablet,
      SignedInDeviceKind.browser => w.devicesBrowser,
      SignedInDeviceKind.tv => w.devicesTv,
      SignedInDeviceKind.unknown => w.devicesUnknown,
    };

String deviceKind(ReaderStrings w, SignedInDeviceKind kind) =>
    deviceTitle(w, null, kind);

IconData deviceIcon(SignedInDeviceKind kind) => switch (kind) {
  SignedInDeviceKind.phone => Icons.phone_iphone,
  SignedInDeviceKind.tablet => Icons.tablet_mac,
  SignedInDeviceKind.browser => Icons.language,
  SignedInDeviceKind.tv => Icons.tv,
  SignedInDeviceKind.unknown => Icons.devices,
};

String deviceActivity(BuildContext context, int? at) {
  final w = context.words;
  final seen = lastSeen(at, DateTime.now());
  return switch (seen.unit) {
    LastSeen.never => w.devicesNotUsedYet,
    LastSeen.now => w.devicesActiveNow,
    LastSeen.minutes => w.agoMinutes(seen.count, seen.count),
    LastSeen.hours => w.agoHours(seen.count, seen.count),
    LastSeen.yesterday => w.agoYesterday,
    LastSeen.days => w.agoDays(seen.count, seen.count),
    LastSeen.date => MaterialLocalizations.of(
      context,
    ).formatMediumDate(DateTime.fromMillisecondsSinceEpoch(at! * 1000)),
  };
}

String biometricName(ReaderStrings w, BiometricKind kind) {
  final apple = defaultTargetPlatform == TargetPlatform.iOS;
  return switch (kind) {
    BiometricKind.face => apple ? 'Face ID' : w.adminDoorFace,
    BiometricKind.fingerprint => apple ? 'Touch ID' : w.adminDoorFingerprint,
    BiometricKind.none => w.adminDoorPassword,
  };
}
