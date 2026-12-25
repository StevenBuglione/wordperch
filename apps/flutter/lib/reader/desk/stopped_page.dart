import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../domain/last_lines.dart';
import '../../kit.dart';
import '../../ui/couch/bands.dart';
import '../../ui/couch/button.dart';
import '../front/couch/look.dart';
import '../front/reading_button.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'open.dart';

class StoppedPage extends StatefulWidget {
  const StoppedPage(this.session, this.book, {this.listens = true, super.key});
  final LibrarySession session;
  final CatalogBook book;
  final bool listens;

  @override
  State<StoppedPage> createState() => _StoppedPageState();
}

class _StoppedPageState extends State<StoppedPage> {
  List<String> _lines = const [];
  ReadingWay? _way;
  Timer? _next;
  int _at = 0;
  bool _held = false, _left = false;

  @override
  void initState() {
    super.initState();
    unawaited(_gather());
  }

  @override
  void dispose() {
    _next?.cancel();
    super.dispose();
  }

  Future<void> _gather() async {
    final session = widget.session, id = widget.book.id;
    var lines = const <String>[];
    var way = session.returningWay(id);
    try {
      final gathered = stoppedLines(session, widget.book);
      way ??= await session.openingWay(id);
      lines = await gathered;
    } on Object catch (_) {
      lines = const [];
    }
    if (!mounted) return;
    final last = way == ReadingWay.focus || !widget.listens
        ? ReadingWay.focus
        : ReadingWay.listen;
    if (lines.isEmpty) return _go(last);
    setState(() {
      _lines = lines;
      _way = last;
    });
    _wait();
  }

  void _wait() {
    _next?.cancel();
    if (_held || MediaQuery.accessibleNavigationOf(context)) return;
    _next = Timer(unhurried(_lines[_at]), () {
      if (_at + 1 < _lines.length) return _turn(1);
      if (_way case final way?) _go(way);
    });
  }

  void _turn(int by) {
    final to = _at + by;
    if (to < 0 || to >= _lines.length) return;
    setState(() => _at = to);
    _wait();
  }

  void _go(ReadingWay way) {
    if (_left || !mounted) return;
    _left = true;
    _next?.cancel();
    Navigator.pop(context, way);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (_lines.isEmpty || event is KeyUpEvent) return KeyEventResult.ignored;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowUp:
        _held = true;
        _turn(-1);
      case LogicalKeyboardKey.arrowDown:
        _turn(1);
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => CouchPage(
    widget.session,
    widget.book,
    Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onKeyEvent: _key,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(
          CouchSize.edge,
          CouchSize.between,
          CouchSize.edge,
          CouchSize.between,
        ),
        child: _way == null ? const CouchWaiting() : _told(context),
      ),
    ),
  );

  Widget _told(BuildContext context) {
    final words = context.words;
    final still = MediaQuery.disableAnimationsOf(context);
    final line = _lines[_at];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          words.couchWhereStopped,
          CouchSize.body,
          color: Tones.of(context).coverCaption,
          lines: 1,
        ),
        Expanded(
          child: Semantics(
            liveRegion: true,
            child: AnimatedSwitcher(
              duration: Duration(milliseconds: still ? 0 : 900),
              reverseDuration: Duration(milliseconds: still ? 0 : 380),
              switchInCurve: const Interval(.35, 1, curve: Curves.easeOut),
              layoutBuilder: (now, before) => Stack(
                alignment: AlignmentDirectional.centerStart,
                fit: StackFit.expand,
                children: [...before, ?now],
              ),
              child: Align(
                key: ValueKey(_at),
                alignment: AlignmentDirectional.centerStart,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 1480),
                  child: _BookWords(line),
                ),
              ),
            ),
          ),
        ),
        CouchBand(child: _ways(words)),
      ],
    );
  }

  Widget _ways(ReaderStrings words) {
    final names = {
      if (widget.listens) ReadingWay.listen: words.settingsListen,
      ReadingWay.focus: words.settingsFocus,
    };
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 20,
      children: [
        for (final MapEntry(key: way, value: name) in names.entries)
          CouchButton(
            name,
            readingMarks[way],
            () => _go(way),
            first: way == _way,
          ),
      ],
    );
  }
}

class _BookWords extends StatelessWidget {
  const _BookWords(this.line);
  final String line;

  static const _sizes = [76.0, 66.0, 56.0, 48.0, 42.0, 36.0, 31.0];

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final scaler = MediaQuery.textScalerOf(context);
      final ink = Tones.of(context).ink;
      TextStyle style(double size) =>
          type(size, book: true, color: ink, height: 1.3, tracking: -.4);
      final size = _sizes.firstWhere((size) {
        final shape = TextPainter(
          text: TextSpan(text: line, style: style(size)),
          textDirection: Directionality.of(context),
          textScaler: scaler,
        )..layout(maxWidth: room.maxWidth);
        final fits = shape.height <= room.maxHeight * .86;
        shape.dispose();
        return fits;
      }, orElse: () => _sizes.last);
      return Text(line, style: style(size), overflow: TextOverflow.fade);
    },
  );
}
