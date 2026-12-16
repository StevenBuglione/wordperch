import 'dart:convert';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import '../data/personal.dart';

/// Match the native debug-only previews. The host platform is responsible
/// for browser sign-in, cancellation and secure account storage.
PersonalAccounts? accountPreview(Uri server, {required bool tv}) {
  if (!kDebugMode || tv) return null;
  const applePreview = bool.fromEnvironment('WORDPERCH_ACCOUNT_PREVIEW');
  final ios = defaultTargetPlatform == TargetPlatform.iOS;
  if (!(ios && applePreview) &&
      defaultTargetPlatform != TargetPlatform.android) {
    return null;
  }
  const channel = MethodChannel('wordperch/account-preview');
  return PersonalAccounts(
    (path, command) async {
      if (path != 'account') return null;
      return channel.invokeMethod<String>('account', {
        'server': server.toString(),
        'command': jsonEncode(command),
      });
    },
    supported: ios
        ? const {PersonalProvider.chatgpt}
        : const {PersonalProvider.chatgpt, PersonalProvider.openrouter},
  );
}
