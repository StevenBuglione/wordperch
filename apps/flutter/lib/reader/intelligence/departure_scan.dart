import 'dart:async';

import '../../data/personal.dart';
import 'device_controller.dart';

enum Departure {
  signOut(
    'Before you sign out',
    'Sign out of WordPerch',
    'Signing out of WordPerch leaves your AI accounts unchanged. You can disconnect them here.',
  ),
  server(
    'Before you switch servers',
    'Continue',
    'Your AI connections stay on this device. You may need to return to this server to manage them.',
  ),
  delete(
    'Before you delete your profile',
    'Review deletion',
    'Deleting your profile won’t revoke AI access. Disconnect these accounts now or you may lose access to their controls.',
  );

  const Departure(this.title, this.action, this.detail);
  final String title, action, detail;
}

typedef ReviewItem = ({PersonalProvider provider, int slot, String label});

String? _label(DeviceAccount value) {
  if (const {
    'CHECK_CHATGPT',
    'CHECK_KEYS',
    'LOCAL_ONLY',
  }.contains(value.notice)) {
    return summarize([value]).label;
  }
  if (value.state == 'UNKNOWN' ||
      const {'FAILED', 'BUSY', 'UNAVAILABLE'}.contains(value.notice)) {
    return 'Couldn’t check this device';
  }
  return value.state == 'SIGNED_OUT' ? null : summarize([value]).label;
}

/// Bound the whole device check. Each status runs serially. A timeout leaves
/// unresolved slots visible for review and starts no further commands.
Future<List<ReviewItem>> reviewAccounts(
  PersonalAccounts accounts,
  String reader, {
  bool Function()? cancelled,
}) async {
  if (accounts.sampleOnly) return const [];
  final clock = Stopwatch()..start();
  const deadline = Duration(seconds: 3);
  final items = <ReviewItem>[];
  bool expired = false;
  for (final provider in accounts.supported) {
    for (var slot = 0; slot < provider.slots; slot++) {
      if (cancelled?.call() == true) return const [];
      final remaining = deadline - clock.elapsed;
      DeviceAccount value = DeviceAccount.failed;
      if (!expired && remaining > Duration.zero) {
        value = await accounts
            .command(reader, provider, PersonalAction.status, slot: slot)
            .timeout(
              remaining,
              onTimeout: () {
                expired = true;
                return DeviceAccount.failed;
              },
            );
      }
      final label = _label(value);
      if (label != null) {
        items.add((provider: provider, slot: slot, label: label));
      }
    }
  }
  return items;
}
