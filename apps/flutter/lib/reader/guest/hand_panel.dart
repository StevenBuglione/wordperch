import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../couch/rows.dart';
import '../i18n/language.dart';
import '../tv/panel.dart';
import 'guest.dart';

export 'guest.dart' show HandKind;

String handNamed(ReaderStrings w, String kind) => switch (kind) {
  'draft' => w.withTvGoOnNote,
  'note' => w.withTvGoOnPage,
  'chat' => w.withTvGoOnChat,
  'list' => w.libraryMenuAddToList,
  'source' => w.withTvGoOnSource,
  _ => w.withTvGoOnProblem,
};

Future<Null> Function(BuildContext)? bookOnPhone(
  TvGuest? guest,
  HandKind kind,
  CatalogBook book,
) {
  if (guest == null || !guest.canHandOver) return null;
  return (context) async {
    await continueOnPhone(
      context,
      guest,
      kind,
      book: book.id,
      title: book.title,
    );
  };
}

Future<void> continueOnPhone(
  BuildContext context,
  TvGuest guest,
  HandKind kind, {
  String? book,
  String? target,
  String? title,
  String? link,
}) async {
  final id = guest.handOver(
    kind,
    book: book,
    target: target,
    title: title,
    link: link,
  );
  if (id == null) return;
  await showTvPanel<void>(context, (_) => _Hand(guest, id, kind, title));
}

class _Hand extends StatefulWidget {
  const _Hand(this.guest, this.id, this.kind, this.title);
  final TvGuest guest;
  final String id;
  final HandKind kind;
  final String? title;

  @override
  State<_Hand> createState() => _HandState();
}

class _HandState extends State<_Hand> {
  static const _seen = Duration(seconds: 3);
  Timer? _leaving;

  bool get _taken => widget.guest.taken.value == widget.id;

  @override
  void initState() {
    super.initState();
    widget.guest.taken.addListener(_look);
  }

  void _look() {
    if (!mounted) return;
    setState(() {});
    if (_taken) _leaving ??= Timer(_seen, _leave);
  }

  void _leave() {
    if (mounted && ModalRoute.of(context)?.isCurrent == true) {
      Navigator.pop(context);
    }
  }

  @override
  void dispose() {
    widget.guest.taken.removeListener(_look);
    _leaving?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    return TvPanel(
      handNamed(w, widget.kind.name),
      Padding(
        padding: const EdgeInsets.fromLTRB(48, 0, 48, 44),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (widget.title case final title?)
              text(title, CouchText.name, book: true, color: muted, lines: 2),
            const Spacer(),
            AnimatedSwitcher(
              duration: motion(context, 240),
              child: WpGlyph(
                _taken ? Icons.check : Icons.phone_iphone,
                key: ValueKey(_taken),
                size: 112,
                color: tones.ink,
              ),
            ),
            gap(30),
            Semantics(
              liveRegion: true,
              child: text(
                _taken ? w.tvHandTaken : w.tvHandTitle,
                CouchText.head,
                bold: true,
                tracking: -.6,
                lines: 2,
              ),
            ),
            if (!_taken) ...[
              gap(14),
              text(w.tvHandHow, CouchText.body, height: 1.4, lines: 4),
              gap(14),
              text(
                w.tvHandKeeps,
                CouchText.small,
                color: muted,
                height: 1.4,
                lines: 4,
              ),
            ],
            const Spacer(flex: 2),
            action(w.tvGuestGoOn, null, _leave, tv: true, first: true),
          ],
        ),
      ),
    );
  }
}
