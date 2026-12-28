import 'package:flutter/widgets.dart';

class SpokenOverlay {
  final portal = OverlayPortalController();
  final anchor = GlobalKey<State<OverlayPortal>>();
  OverlayEntry? _heard;

  void show(BuildContext context) {
    portal.show();
    if (_heard != null) return;
    final heard = _heard = OverlayEntry(
      builder: (_) => Semantics(
        container: true,
        traversalParentIdentifier: anchor.currentState,
        child: const SizedBox.expand(),
      ),
    );
    Overlay.of(context).insert(heard);
  }

  void hide() {
    portal.hide();
    dispose();
  }

  void dispose() {
    _heard
      ?..remove()
      ..dispose();
    _heard = null;
  }
}
