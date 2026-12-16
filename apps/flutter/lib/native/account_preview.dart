import 'dart:convert';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import '../data/personal.dart';

/// Match the Android debug-only preview. The host platform is responsible
/// for browser sign-in, cancellation and secure account storage.
PersonalAccounts? accountPreview(Uri server, {required bool tv}) {
  if (!kDebugMode || tv || defaultTargetPlatform != TargetPlatform.android) {
    return null;
  }
  const channel = MethodChannel('wordperch/account-preview');
  return PersonalAccounts((path, command) async {
    if (path != 'account') return null;
    return channel.invokeMethod<String>('account', {
      'server': server.toString(),
      'command': jsonEncode(command),
    });
  });
}
