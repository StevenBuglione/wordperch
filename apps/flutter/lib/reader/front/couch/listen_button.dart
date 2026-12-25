import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../ui/couch/button.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../tv_controls.dart';
import 'here_time.dart';

class ListenButton extends StatelessWidget {
  const ListenButton(
    this.session,
    this.book, {
    required this.here,
    required this.open,
    required this.hold,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final HereTime? here;
  final VoidCallback open;
  final void Function(BuildContext button) hold;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: session.onTv,
    builder: (context, controls, _) =>
        controls == null || controls.r.bookId != book.id
        ? _button(context, null)
        : ListenableBuilder(
            listenable: controls,
            builder: (context, _) =>
                _button(context, controls.playing ? controls : null),
          ),
  );

  Widget _button(BuildContext context, TvControls? playing) {
    final words = context.words, place = here;
    final reads = playing != null;
    final name = reads ? words.couchPause : words.settingsListen;
    return CouchButton(
      name,
      reads ? Icons.pause : Icons.play_arrow_rounded,
      reads ? playing.pause : open,
      value: reads ? null : place?.time,
      face: place == null
          ? null
          : HereLine(
              reads ? HereTime(null, place.share) : place,
              size: 29,
              bar: const Size(54, 7),
              gap: 16,
              timeless: name,
              icon: reads ? Icons.pause : Icons.play_arrow_rounded,
            ),
      hold: () => hold(context),
      first: true,
    );
  }
}
