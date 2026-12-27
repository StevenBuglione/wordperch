import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

void leavePage(BuildContext context, [Object? result]) {
  if (!context.mounted) return;
  final route = ModalRoute.of(context), navigator = route?.navigator;
  if (route == null || navigator == null || !route.isActive) return;
  if (route.isCurrent) {
    navigator.pop(result);
  } else {
    navigator.removeRoute(route, result);
  }
}

Future<T> holdPage<T>(BuildContext context, Future<T> Function() work) async {
  final route = ModalRoute.of(context);
  final hold = _Hold();
  route?.registerPopEntry(hold);
  try {
    return await work();
  } finally {
    route?.unregisterPopEntry(hold);
  }
}

class _Hold implements PopEntry<Object?> {
  @override
  final ValueListenable<bool> canPopNotifier = const AlwaysStoppedAnimation(
    false,
  );

  @override
  void onPopInvoked(bool didPop) {}

  @override
  void onPopInvokedWithResult(bool didPop, Object? result) {}
}
