import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../data/edition.dart';
import '../data/progress.dart';
import '../data/reading_settings.dart';
import '../domain/narration.dart';
import '../domain/server_voice.dart';
import '../speech/native_speaker.dart'
    if (dart.library.js_interop) '../speech/web_speaker.dart';
import 'library_session.dart';

class FirstWords extends StatefulWidget {
  const FirstWords(this.session, this.book, {required this.child, super.key});
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;

  static const settles = Duration(milliseconds: 500);

  @override
  State<FirstWords> createState() => _FirstWordsState();
}

class _FirstWordsState extends State<FirstWords> {
  Timer? _settled;
  bool _here = false;
  late final AppLifecycleListener _life;

  @override
  void initState() {
    super.initState();
    _life = AppLifecycleListener(onResume: _wait);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final here = ModalRoute.isCurrentOf(context) ?? true;
    if (here == _here) return;
    _here = here;
    _wait();
  }

  @override
  void didUpdateWidget(FirstWords old) {
    super.didUpdateWidget(old);
    final was = old.book, now = widget.book;
    if (was?.id != now?.id ||
        was?.edition != now?.edition ||
        was?.percent != now?.percent ||
        was?.chapterWordsLeft != now?.chapterWordsLeft) {
      _wait();
    }
  }

  @override
  void dispose() {
    _settled?.cancel();
    _life.dispose();
    super.dispose();
  }

  void _wait() {
    _settled?.cancel();
    final book = widget.book;
    if (!_here || book == null) return;
    _settled = Timer(FirstWords.settles, () => unawaited(_get(book)));
  }

  Future<void> _get(CatalogBook book) async {
    final session = widget.session, reader = session.reader.id;
    try {
      final look = await ReadingSettings.open(book.id, reader: reader);
      if (ServerVoice.parse(look.voice) != null) return;
      unawaited(warmVoice(look.voice));
      final edition = book.edition;
      if (edition == null || session.offline || book.loan != null) return;
      final place = await Progress(session.api, edition, reader).current();
      if (place == null || !_wants(book)) return;
      final text = await Editions(session.api).textAt(edition, place.href);
      final rest = NarrationTrack(text).rest(place.offset);
      if (rest == null || !_wants(book)) return;
      await readyVoice(
        text.substring(rest.start, rest.end),
        listenRate(look.rate),
        look.voice,
      );
    } on Object catch (_) {}
  }

  bool _wants(CatalogBook book) =>
      mounted && _here && widget.book?.id == book.id;

  @override
  Widget build(BuildContext context) => widget.child;
}
