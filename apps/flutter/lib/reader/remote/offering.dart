import 'package:material_ui/material_ui.dart';

import '../../ui/afloat.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../remote_screen.dart';
import 'handed.dart';
import 'offer_card.dart';

class TvOffering {
  TvOffering(this.session, this._navigator) {
    session.tvOffer.addListener(_look);
    _look();
  }
  final LibrarySession session;
  final NavigatorState? Function() _navigator;
  OverlayEntry? _entry;
  bool _due = false, _closed = false;

  void _look() {
    if (_due || _closed) return;
    _due = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _due = false;
      if (!_closed) _show(session.tvOffer.asks != null);
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  void _show(bool on) {
    final overlay = _navigator()?.overlay;
    if (on == (_entry != null) || overlay == null) return;
    if (!on) return _hide();
    overlay.insert(_entry = OverlayEntry(builder: _build));
  }

  void _hide() {
    _entry
      ?..remove()
      ..dispose();
    _entry = null;
  }

  Widget _build(BuildContext context) => ListenableBuilder(
    listenable: session.tvOffer,
    builder: (context, _) {
      final offer = session.tvOffer, w = context.words;
      final tv = offer.asks;
      if (tv == null) return const SizedBox.shrink();
      if (offer.handing != null) {
        return Afloat(
          key: ValueKey(tv.handoff!.id),
          child: Semantics(liveRegion: true, child: HandedCard(session, tv)),
        );
      }
      final field = tv.field!;
      return Afloat(
        key: ValueKey(field.id),
        child: OfferCard(
          Icons.keyboard_outlined,
          w.withTvType(tv.name),
          field.label,
          () => showRemote(_navigator()!.context, session, tv.id, tv.name),
          () => offer.decline(field.id),
        ),
      );
    },
  );

  void dispose() {
    _closed = true;
    session.tvOffer.removeListener(_look);
    _hide();
  }
}
